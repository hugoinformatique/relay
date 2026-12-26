import RelayKit
import SwiftUI

/// Les demandes enregistrées, ouvertes depuis la saisie : en choisir une remplit sans envoyer ni effacer.
struct PromptPicker: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @Environment(\.dismiss) private var dismiss
  var conversation: Conversation
  var session: Session
  @State private var typed = ""
  @State private var isSaving = false

  private var folders: [String] { [session.cwd, session.projectPath].compactMap(\.self) }

  var body: some View {
    NavigationStack {
      List {
        Loaded(value: store.prompts, failure: store.failures[.prompts], retry: { await store.read(.prompts) }) { prompts in
          let found = Saved.offered(prompts, folders: folders, typed: typed)
          if prompts.isEmpty { Quiet(title: "Aucune demande enregistrée", message: "Enregistrez les phrases qui reviennent : elles seront là sur tous vos appareils.").bare() }
          else if found.isEmpty { Text("Aucune demande ne correspond").foregroundStyle(Ink.soft).bare() }
          ForEach(found) { prompt in
            Button {
              conversation.draft = Saved.added(conversation.draft, prompt.text)
              Haptics.tick()
              dismiss()
            } label: { PromptRow(prompt: prompt) }
              .buttonStyle(.plain).rowCard()
          }
        }
        if !conversation.draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
          Section { Button("Enregistrer cette demande", systemImage: "bookmark") { isSaving = true }.rowCard() }
        }
      }
      .listStyle(.insetGrouped).page()
      .searchable(text: $typed, placement: .navigationBarDrawer(displayMode: .always), prompt: "Filtrer les demandes")
      .navigationTitle("Demandes enregistrées").toolbarTitleDisplayMode(.inline)
      .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Fermer", systemImage: "xmark") { dismiss() } } }
      .sheet(isPresented: $isSaving) { PromptForm(draft: conversation.draft, folders: folders).environment(store).environment(model).tint(Ink.accent) }
    }
    .presentationDetents([.medium, .large])
    .task { await store.read(.prompts) }
  }
}

private struct PromptRow: View {
  var prompt: SavedPrompt

  var body: some View {
    VStack(alignment: .leading, spacing: 3) {
      Text(prompt.name).font(.body.weight(.semibold))
      Text(prompt.text).font(.subheadline).foregroundStyle(Ink.soft).lineLimit(2)
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .padding(.vertical, 2)
    .contentShape(.rect)
  }
}

/// Enregistre une demande nouvelle, ou change celle qu'on lui donne.
struct PromptForm: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @Environment(\.dismiss) private var dismiss
  private var prompt: SavedPrompt?
  private var folders: [String]
  @State private var name: String
  @State private var text: String
  /// `nil` : rien de choisi, le projet de la session est proposé. Vide : partout.
  @State private var scope: String?
  @State private var isChecked = false
  @State private var isSaving = false
  @State private var failure: Failure?

  init(prompt: SavedPrompt? = nil, draft: String = "", folders: [String] = []) {
    (self.prompt, self.folders) = (prompt, folders)
    _name = State(initialValue: prompt?.name ?? "")
    _text = State(initialValue: prompt?.text ?? draft)
    _scope = State(initialValue: prompt.map { $0.projectPath ?? "" })
  }

  private var chosen: String {
    scope ?? store.projects?.first { project in folders.contains { Saved.inside($0, project.path) } }?.path ?? ""
  }

  var body: some View {
    NavigationStack {
      Form {
        Section {
          TextField("Nom", text: $name, prompt: .hint("Nom")).accessibilityLabel("Nom")
          TextField("La demande", text: $text, prompt: .hint("La demande"), axis: .vertical).lineLimit(3...12).accessibilityLabel("La demande")
          Picker("La proposer", selection: Binding { chosen } set: { scope = $0 }) {
            Text("Partout").tag("")
            ForEach(store.projects ?? []) { Text("Dans \($0.name)").tag($0.path) }
            if !chosen.isEmpty, store.projects?.contains(where: { $0.path == chosen }) != true { Text("Projet introuvable").tag(chosen) }
          }
        } footer: {
          if isChecked, trimmed(name).isEmpty { Text("Donnez un nom à cette demande").foregroundStyle(Ink.danger) }
          else if isChecked, trimmed(text).isEmpty { Text("Écrivez la demande").foregroundStyle(Ink.danger) }
        }
        .listRowBackground(Ink.card)
        if let failure { Section { FailureView(failure: failure) }.listRowInsets(EdgeInsets()).listRowBackground(Color.clear) }
      }
      .page()
      .navigationTitle(prompt == nil ? "Enregistrer une demande" : "Modifier la demande").toolbarTitleDisplayMode(.inline)
      .toolbar {
        ToolbarItem(placement: .cancellationAction) { Button("Fermer", systemImage: "xmark") { dismiss() } }
        ToolbarItem(placement: .confirmationAction) {
          Button { save() } label: { if isSaving { ProgressView() } else { Text("Enregistrer").foregroundStyle(.white) } }
            .prominent().disabled(isSaving || store.link != .online)
        }
      }
    }
    .presentationDetents([.medium, .large])
    .task { if store.projects == nil { await store.read(.projects) } }
  }

  private func trimmed(_ value: String) -> String { value.trimmingCharacters(in: .whitespacesAndNewlines) }

  private func save() {
    isChecked = true
    guard !trimmed(name).isEmpty, !trimmed(text).isEmpty else { return }
    let settings = PromptSettings(name: trimmed(name), projectPath: chosen.isEmpty ? nil : chosen, text: text)
    Task {
      (isSaving, failure) = (true, nil)
      defer { isSaving = false }
      do {
        if let prompt { _ = try await store.api.update(prompt: prompt.id, settings) } else { _ = try await store.api.create(prompt: settings) }
        await store.read(.prompts)
        Haptics.drop()
        dismiss()
      } catch {
        Haptics.failure()
        let found = error as? Failure ?? .offline
        failure = found.code == "invalid_message" ? Failure("invalid_request_text", detail: found.detail) : found
      }
    }
  }
}

/// Le rangement des demandes, dans les Réglages.
struct PromptSettingsView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  private enum Editing: Hashable, Identifiable {
    case new
    case edit(SavedPrompt)
    case schedule(SavedPrompt)
    var id: Self { self }
  }
  @State private var form: Editing?
  @State private var removing: SavedPrompt?

  var body: some View {
    List {
      Loaded(value: store.prompts, failure: store.failures[.prompts], retry: { await store.read(.prompts) }) { prompts in
        if prompts.isEmpty { Quiet(title: "Aucune demande enregistrée", message: "Enregistrez les phrases qui reviennent : elles seront là sur tous vos appareils.").bare() }
        ForEach(prompts) { prompt in
          Button { form = .edit(prompt) } label: { PromptRow(prompt: prompt) }
            .buttonStyle(.plain).rowCard()
            .swipeActions(edge: .trailing) { Button("Supprimer", systemImage: "trash") { removing = prompt }.tint(Ink.danger) }
            .swipeActions(edge: .leading) { if store.can("routines") { Button("Programmer", systemImage: "clock") { form = .schedule(prompt) }.tint(Ink.action) } }
            .contextMenu {
              Button("Modifier", systemImage: "pencil") { form = .edit(prompt) }
              if store.can("routines") { Button("Programmer", systemImage: "clock") { form = .schedule(prompt) } }
              Button("Supprimer", systemImage: "trash", role: .destructive) { removing = prompt }
            }
        }
      }
    }
    .listStyle(.insetGrouped).page()
    .navigationTitle("Demandes enregistrées").toolbarTitleDisplayMode(.inline)
    .toolbar { ToolbarItem(placement: .topBarTrailing) { Button("Ajouter une demande", systemImage: "plus") { form = .new } } }
    .refreshable { await store.read(.prompts) }
    .task { await store.read(.prompts) }
    .sheet(item: $form) { form in
      Group {
        switch form {
        case .new: PromptForm()
        case .edit(let prompt): PromptForm(prompt: prompt)
        case .schedule(let prompt): RoutineForm(name: prompt.name, text: prompt.text, cwd: prompt.projectPath)
        }
      }
      .environment(store).environment(model).tint(Ink.accent)
    }
    .confirmationDialog("Supprimer « \(removing?.name ?? "") » ?", isPresented: Binding { removing != nil } set: { if !$0 { removing = nil } }, titleVisibility: .visible, presenting: removing) { prompt in
      Button("Supprimer", role: .destructive) { Task { await model.attempt { try await store.api.remove(prompt: prompt.id) }; await store.read(.prompts) } }
    } message: { _ in Text("Elle disparaît de tous vos appareils. Les messages déjà envoyés restent.") }
  }
}
