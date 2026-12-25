import RelayKit
import SwiftUI

/// Les modifications pas encore enregistrées d'un projet ou d'une copie : les relire, puis en faire un commit.
struct ReviewView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @Environment(\.dismiss) private var dismiss
  var project: String
  /// Copie de travail, si ce n'est pas le dossier du projet.
  var folder: String?
  /// Session d'où l'on vient : c'est à elle qu'une correction se demande.
  var session: String?
  @State private var changes: Changes?
  @State private var failure: Failure?
  @State private var left: Set<String> = []
  @State private var open: Set<String> = []
  @State private var message = ""
  @State private var isSaving = false
  @State private var refusal: Failure?
  @State private var saved: GitCommit?
  @FocusState private var isWriting: Bool

  var body: some View {
    ScrollViewReader { list in
      List {
        if let saved {
          Section {
            VStack(alignment: .leading, spacing: 2) {
              Text("Enregistré dans le commit \(saved.shortHash)").font(.body.weight(.semibold))
              Text(saved.subject).font(.subheadline).foregroundStyle(Ink.soft)
            }
            .accessibilityElement(children: .combine).rowCard().id(Self.top)
          }
        }
        if let session, store.session(session)?.mood == .working {
          Quiet(title: "L’agent travaille encore", message: "Ses prochaines modifications n’apparaîtront ici qu’après une nouvelle lecture. Tirez la page vers le bas pour relire.").bare()
        }
        Loaded(value: changes, failure: failure, retry: read) { changes in
          if changes.unfinished { Quiet(title: "Une fusion est à terminer", message: "Terminez-la dans le terminal, ou demandez-le à l’agent. Vous pourrez ensuite enregistrer d’ici.").bare() }
          if changes.files.isEmpty { Quiet(title: "Tout est enregistré", message: "Les prochaines modifications apparaîtront ici.").bare() } else {
            Section {
              ForEach(changes.files, id: \.path) { row($0, canChoose: !changes.unfinished).rowCard() }
            } header: { heading(changes) } footer: {
              if changes.truncated { Note("La liste est trop longue pour être affichée en entier. Le reste se relira après ce premier commit.") }
            }
          }
        }
      }
      .listStyle(.insetGrouped).page()
      .navigationTitle("Relire").navigationSubtitle(changes?.branch ?? "")
      .toolbarTitleDisplayMode(.inline)
      .toolbarVisibility(.hidden, for: .tabBar)
      .scrollDismissesKeyboard(.interactively)
      .scrollEdgeEffectStyle(.hard, for: .top)
      .safeAreaBar(edge: .bottom) { if let changes, !changes.files.isEmpty, !changes.unfinished { bar(changes) } }
      .refreshable { await read() }
      .task { if changes == nil { await read() } }
      // Ce qui vient d'être enregistré se dit en haut : on y remonte.
      .onChange(of: saved?.hash) { if saved != nil { withAnimation(.snappy) { list.scrollTo(Self.top, anchor: .bottom) } } }
    }
  }

  private static let top = "enregistré"

  // MARK: Relire

  private func heading(_ changes: Changes) -> some View {
    let count = changes.files.count - left.count
    return HStack {
      SectionTitle(left.isEmpty ? Format.plural(count, "fichier", "fichiers") : "\(Format.plural(count, "fichier", "fichiers")) sur \(changes.files.count)")
      Spacer()
      if changes.files.count > 1, !changes.unfinished {
        Button(left.isEmpty ? "Aucun" : "Tous") { left = left.isEmpty ? Set(changes.files.map(\.path)) : [] }
          .font(.subheadline.weight(.medium)).textCase(nil)
          .accessibilityLabel(left.isEmpty ? "Ne choisir aucun fichier" : "Choisir tous les fichiers")
      }
    }
  }

  private func row(_ file: UnsavedFile, canChoose: Bool) -> some View {
    VStack(alignment: .leading, spacing: 10) {
      HStack(spacing: 12) {
        if canChoose {
          let isChosen = !left.contains(file.path)
          Button {
            Haptics.tick()
            left.formSymmetricDifference([file.path])
          } label: {
            Image(systemName: isChosen ? "checkmark.circle.fill" : "circle").font(.title3).foregroundStyle(isChosen ? Ink.accent : Ink.soft).frame(width: 32, height: 44).contentShape(.rect)
          }
          .accessibilityLabel("Enregistrer \(Format.name(of: file.path))")
          .accessibilityAddTraits(isChosen ? .isSelected : [])
        }
        Button { withAnimation(.snappy) { open.formSymmetricDifference([file.path]) } } label: { title(file) }
      }
      .buttonStyle(.plain)
      if open.contains(file.path) {
        if let from = file.from { Text("Avant : \(from)").font(.caption).foregroundStyle(Ink.soft) }
        if !file.patch.isEmpty { DiffView(patch: file.patch) } else {
          Text(file.truncated ? "Trop long pour être affiché ici. Ouvrez-le sur le serveur." : "Aucun texte à montrer : fichier vide, binaire ou simplement renommé.").font(.caption).foregroundStyle(Ink.soft)
        }
        if session != nil {
          Button("Demander une correction") { ask("Dans \(file.path) : ") }.font(.subheadline.weight(.medium)).buttonStyle(.borderless)
        }
      }
    }
  }

  private func title(_ file: UnsavedFile) -> some View {
    HStack(spacing: 8) {
      VStack(alignment: .leading, spacing: 1) {
        Text(Format.name(of: file.path)).font(.subheadline.weight(.medium)).lineLimit(1)
        Text("\(file.change.word), \(file.path)").font(.caption).foregroundStyle(Ink.soft).lineLimit(1).truncationMode(.middle)
      }
      Spacer(minLength: 8)
      Lines(added: file.added, removed: file.removed)
      Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(.tertiary).rotationEffect(.degrees(open.contains(file.path) ? 90 : 0))
    }
    .contentShape(.rect)
  }

  /// Prépare la demande dans la conversation, sans l'envoyer.
  private func ask(_ text: String) {
    guard let session else { return }
    let conversation = store.conversation(session)
    conversation.draft = [conversation.draft.trimmingCharacters(in: .whitespacesAndNewlines), text].filter { !$0.isEmpty }.joined(separator: "\n\n")
    dismiss()
  }

  // MARK: Enregistrer

  private func bar(_ changes: Changes) -> some View {
    let chosen = changes.files.filter { !left.contains($0.path) }
    return VStack(alignment: .leading, spacing: 12) {
      if let refusal { Refusal(failure: refusal, ask: session == nil ? nil : { ask($0) }) { Task { await read() } } }
      TextField("Message du commit", text: $message, prompt: .hint("Ce que ces modifications changent"), axis: .vertical)
        .lineLimit(1...4).focused($isWriting)
        .padding(.horizontal, 16).padding(.vertical, 12)
        .background(Ink.sunken, in: .rect(cornerRadius: 18))
        .accessibilityLabel("Message du commit")
      Button { save(changes, chosen) } label: {
        if isSaving { ProgressView().frame(maxWidth: .infinity) } else { Text("Enregistrer \(Format.plural(chosen.count, "fichier", "fichiers"))").frame(maxWidth: .infinity) }
      }
      .prominent().controlSize(.large)
      .disabled(isSaving || chosen.isEmpty || message.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
    }
    .padding(14)
    .background(Ink.card, in: .rect(cornerRadius: 30))
    .shadow(color: .black.opacity(0.1), radius: 18, y: 6)
    .padding(.horizontal, 12).padding(.bottom, 8)
  }

  private func save(_ changes: Changes, _ chosen: [UnsavedFile]) {
    isWriting = false
    Task {
      isSaving = true
      defer { isSaving = false }
      do {
        let wanted = CommitChanges(files: chosen.map { ReadFile(path: $0.path, stamp: $0.stamp) }, head: changes.head, message: message)
        let commit = try await store.api.commit(project, in: folder, wanted)
        Haptics.drop()
        message = ""
        await read()
        withAnimation(.snappy) { saved = commit }
      } catch is CancellationError {} catch {
        Haptics.failure()
        withAnimation(.snappy) { refusal = error as? Failure ?? .offline }
      }
    }
  }

  private func read() async {
    do {
      let next = try await store.api.changes(project, in: folder)
      // Peu de fichiers : autant les lire tout de suite.
      if changes == nil, next.files.count <= 3 { open = Set(next.files.map(\.path)) }
      (changes, failure, refusal, left) = (next, nil, nil, [])
    } catch is CancellationError {} catch { failure = error as? Failure ?? .offline }
  }
}

/// Pourquoi rien n'a été enregistré. Ce que disent les contrôles du projet se lit sans rien déplier.
private struct Refusal: View {
  var failure: Failure
  var ask: ((String) -> Void)?
  var again: () -> Void

  var body: some View {
    VStack(alignment: .leading, spacing: 6) {
      Text(failure.what).font(.subheadline.weight(.semibold))
      Text(failure.fix).font(.footnote).foregroundStyle(Ink.soft)
      if let detail = failure.detail, failure.code == "commit_refused" {
        ScrollView { Text(detail).font(.caption.monospaced()).textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading) }
          .frame(maxHeight: 110).fixedSize(horizontal: false, vertical: true)
        if let ask {
          Button("Demander à l’agent") { ask("Le commit est refusé par les contrôles du projet. Corrige ce qui bloque, sans enregistrer :\n\n\(detail)") }
            .font(.subheadline.weight(.medium))
        }
      }
      if failure.code == "changes_moved" { Button("Relire les fichiers", action: again).font(.subheadline.weight(.medium)) }
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .padding(12)
    .background(Ink.danger.opacity(0.1), in: .rect(cornerRadius: 18))
  }
}
