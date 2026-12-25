import RelayKit
import SwiftUI

/// Confier une tâche : d'abord ce que l'on veut, puis à qui et où. Le compte est proposé avec sa raison.
struct NewSessionView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @Environment(\.dismiss) private var dismiss
  @State var folder: String?
  @State var message: String
  @AppStorage("lastTool") private var tool = "claude"
  @State private var account: String?
  @State private var wished = Place.here
  @State private var copy = ""
  @State private var isStarting = false
  @State private var failure: Failure?
  @FocusState private var isWriting: Bool

  private var kind: SessionKind {
    switch tool { case "claude": .claude; case "codex": .codex; case "shell": .shell; default: .assistant }
  }
  private var talks: Bool { kind.talks }

  /// Dans le dossier du projet, dans une copie à elle, ou à la tête d'agents qui ont chacun la leur.
  private enum Place { case here, copy, team }
  /// Une copie part du dernier commit : sans commit, il n'y a rien à copier. Un agent plus ancien
  /// ignorerait ce choix et ouvrirait la session dans le dossier.
  private var places: [Place] {
    guard git?.head != nil else { return [.here] }
    return [.here] + (store.can("projects.copies") ? [.copy] : []) + (talks && store.can("team") ? [.team] : [])
  }
  private var place: Place { places.contains(wished) ? wished : .here }
  private var git: GitSummary? { store.projects?.first { $0.path == folder }?.git }

  var body: some View {
    NavigationStack {
      Form {
        if talks {
          Section {
            TextField("Première demande", text: $message, prompt: .hint("Décrivez la tâche"), axis: .vertical).lineLimit(4...12).focused($isWriting)
              .accessibilityLabel("Première demande")
          } footer: { Note("Vous pouvez aussi commencer sans rien demander.") }
            .listRowBackground(Ink.card)
        }
        Section {
          Picker("Outil", selection: $tool) {
            ForEach(choices, id: \.id) { Text($0.name).tag($0.id) }
          }
          Picker("Dossier", selection: $folder) {
            Text("Dossier personnel").tag(String?.none)
            if let folder, store.projects?.contains(where: { $0.path == folder }) != true { Text(Format.name(of: folder)).tag(String?.some(folder)) }
            ForEach(recent) { Text($0.name).tag(String?.some($0.path)) }
          }
          .pickerStyle(.navigationLink)
          if let owner = ToolId(rawValue: tool), talks, accounts(owner).count > 1 {
            Picker("Compte", selection: $account) {
              ForEach(accounts(owner)) { Text($0.default ? "Principal" : $0.label).tag(String?.some($0.id)) }
            }
          }
        } footer: { if let why { Note(why) } }
          .listRowBackground(Ink.card)
        if places.count > 1 {
          Section {
            Picker("Façon de travailler", selection: Binding { place } set: { wished = $0 }) {
              ForEach(places, id: \.self) { Text(words(of: $0)).tag($0) }
            }
            if place == .copy {
              TextField("Nom de la copie", text: $copy, prompt: .hint("Nom de la copie, facultatif")).accessibilityLabel("Nom de la copie, facultatif")
            }
          } footer: { Note(hint) }
            .listRowBackground(Ink.card)
        }
        if let failure { Section { FailureView(failure: failure) }.listRowInsets(EdgeInsets()).listRowBackground(Color.clear) }
      }
      .page()
      .navigationTitle("Nouvelle session").toolbarTitleDisplayMode(.inline)
      .toolbar {
        ToolbarItem(placement: .cancellationAction) { Button("Fermer", systemImage: "xmark") { dismiss() } }
        ToolbarItem(placement: .confirmationAction) {
          Button { start() } label: { if isStarting { ProgressView() } else { Text(kind == .shell ? "Ouvrir" : "Lancer").foregroundStyle(.white) } }
            .prominent().disabled(isStarting)
        }
      }
    }
    .interactiveDismissDisabled(isStarting)
    .task {
      async let projects: Void = store.read(.projects)
      async let assistants: Void = store.read(.assistants)
      async let tools: Void = store.read(.tools)
      _ = await (projects, assistants, tools)
      if !choices.contains(where: { $0.id == tool }), let first = choices.first { tool = first.id }
      propose()
    }
    .onAppear { isWriting = talks && message.isEmpty }
    .onChange(of: tool) { propose() }
  }

  private func words(of place: Place) -> String {
    switch place { case .here: "Sur place"; case .copy: "Dans une copie"; case .team: "En équipe" }
  }
  private var hint: String {
    switch place {
    case .here: "L’agent modifie directement les fichiers du projet."
    case .copy: "L’agent a ses propres fichiers et sa branche, à partir du dernier commit.\((git?.changes ?? 0) > 0 ? " Vos modifications en cours n’y sont pas." : "")"
    case .team: "L’agent peut en lancer d’autres, chacun dans sa copie, puis relire et réunir leur travail."
    }
  }

  private var choices: [(id: String, name: String)] {
    let known = (store.tools ?? []).filter(\.installed).map { (id: $0.id.rawValue, name: $0.name) }
    let others = (store.assistants ?? []).filter(\.installed).map { (id: $0.id, name: $0.name) }
    // Tant que la liste n'est pas lue, rien ne dit qu'un outil manque.
    return (store.tools == nil ? [("claude", "Claude Code"), ("codex", "Codex")] : known) + others + [("shell", "Terminal")]
  }

  /// Les projets où l'on a travaillé le plus récemment d'abord.
  private var recent: [Project] {
    let used = Dictionary((store.sessions ?? []).map { ($0.projectPath ?? $0.cwd, $0.lastActivityMs ?? $0.createdAtMs) }, uniquingKeysWith: max)
    return (store.projects ?? []).sorted { one, two in
      let (first, second) = (used[one.path] ?? 0, used[two.path] ?? 0)
      return first == second ? one.name.localizedStandardCompare(two.name) == .orderedAscending : first > second
    }
  }

  private func accounts(_ tool: ToolId) -> [Account] { (store.accounts?.accounts ?? []).filter { $0.tool == tool && $0.login != .loggedOut } }

  private func propose() {
    guard let owner = ToolId(rawValue: tool) else { return account = nil }
    account = store.advice(for: owner)?.accountId ?? accounts(owner).first { $0.default }?.id
  }

  private var why: String? {
    guard talks, let owner = ToolId(rawValue: tool), accounts(owner).count > 1, let advice = store.advice(for: owner), advice.accountId == account else { return nil }
    return "Compte conseillé. \(advice.words)."
  }

  private func start() {
    Task {
      (isStarting, failure) = (true, nil)
      defer { isStarting = false }
      do {
        let request = CreateSession(accountId: talks ? account : nil, assistant: kind == .assistant ? tool : nil, copy: place == .copy ? NewCopy(name: copy) : nil, cwd: folder, kind: kind, team: place == .team)
        let session = try await store.create(request, message: talks ? message.trimmingCharacters(in: .whitespacesAndNewlines) : "")
        Haptics.drop()
        dismiss()
        model.show(session: session.id)
      } catch {
        Haptics.failure()
        withAnimation(.snappy) { failure = error as? Failure ?? .offline }
      }
    }
  }
}
