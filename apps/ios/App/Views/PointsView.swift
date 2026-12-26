import RelayKit
import SwiftUI

/// Le retour en arrière : les états gardés, ce qu'un retour changerait, puis ce qui vient d'être fait.
struct PointsSheet: View {
  @Environment(ServerStore.self) private var store
  @Environment(\.dismiss) private var dismiss
  var session: Session
  /// Ouvrir directement sur cet état, choisi depuis sa demande.
  var first: String?
  @State private var path: [Step] = []
  @State private var points: Points?
  @State private var failure: Failure?

  enum Step: Hashable {
    case point(String)
    case done(files: Int, undo: String, draft: String)
    case undone(files: Int)
  }

  var body: some View {
    NavigationStack(path: $path) {
      List {
        Section { Text("Relay garde l’état des fichiers avant chaque demande. Revenir en arrière change vos fichiers, pas la conversation.").font(.subheadline).foregroundStyle(Ink.soft).bare() }
        Loaded(value: points, failure: failure, retry: read) { points in
          if let words = access(points.access) { Quiet(title: words.0, message: words.1).bare() }
          else if points.items.isEmpty { Text("Aucun état gardé pour l’instant. Relay en garde un à chaque demande envoyée.").foregroundStyle(Ink.soft).bare() }
          ForEach(points.items) { point in
            NavigationLink(value: Step.point(point.id)) {
              VStack(alignment: .leading, spacing: 2) {
                Text(Rewind.name(kind: point.kind, text: point.text)).lineLimit(2)
                Text(Format.moment(ms: point.atMs)).font(.subheadline).foregroundStyle(Ink.soft)
              }
              .padding(.vertical, 2)
            }
            .rowCard()
          }
        }
      }
      .listStyle(.insetGrouped).page()
      .navigationTitle("Retour en arrière").toolbarTitleDisplayMode(.inline)
      .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Fermer", systemImage: "xmark") { dismiss() } } }
      .navigationDestination(for: Step.self) { step in
        switch step {
        case .point(let id): PointView(session: session, id: id) { path = [$0] }
        case .done(let files, let undo, let draft): RestoredView(session: session, files: files, undo: undo, draft: draft, close: { dismiss() }) { path = [$0] }
        case .undone(let files): UndoneView(files: files) { dismiss() }
        }
      }
    }
    .task {
      if let first { path = [.point(first)] }
      await read()
    }
  }

  private func access(_ access: PointsAccess) -> (String, String)? {
    switch access {
    case .ready, .unknown: nil
    case .noRepository: ("Ce dossier n’a pas de dépôt Git", "Le retour en arrière demande un dépôt Git avec au moins un commit.")
    case .tooLarge: ("Ce dépôt est trop gros", "Il contient trop de fichiers non suivis pour en garder l’état à chaque demande. Ajoutez au fichier « .gitignore » ce qui n’a pas à être suivi.")
    case .unsupported: ("Cette session ne garde pas d’état", "Seules les sessions Claude Code et Codex le font.")
    }
  }

  private func read() async {
    do { (points, failure) = (try await store.api.points(session.id), nil) }
    catch is CancellationError {} catch { failure = error as? Failure ?? .offline }
  }
}

/// Les refus du retour, avec leurs mots.
private func refusal(_ error: any Error) -> Failure { error as? Failure ?? .offline }

private struct Refused: View {
  var failure: Failure

  var body: some View {
    Group {
      if failure.code == "session_busy" { Quiet(title: "Une session travaille dans ce dossier", message: "Attendez qu’elle ait fini, ou répondez à sa question, puis réessayez.") }
      else if failure.code == "not_a_git_repository" { Quiet(title: "Ce dossier n’a plus de dépôt Git", message: "Le retour en arrière demande un dépôt Git avec au moins un commit.") }
      else { FailureView(failure: failure) }
    }
    .bare()
  }
}

/// Ce qui changera, avant de le faire.
private struct PointView: View {
  @Environment(ServerStore.self) private var store
  var session: Session
  var id: String
  var done: (PointsSheet.Step) -> Void
  @State private var detail: PointDetail?
  @State private var failure: Failure?
  @State private var refused: Failure?
  @State private var isConfirming = false
  @State private var isRestoring = false

  var body: some View {
    List {
      if let refused { Refused(failure: refused) }
      Loaded(value: detail, failure: failure, retry: read) { detail in
        Section {
          VStack(alignment: .leading, spacing: 6) {
            Text(Format.moment(ms: detail.atMs)).font(.subheadline).foregroundStyle(Ink.soft)
            Text("« \(Rewind.name(kind: detail.kind, text: detail.text)) »").font(.headline)
            Text("La conversation, elle, ne recule pas : l’agent se souvient de ce qu’il a fait.").font(.subheadline)
            if !detail.sharedWith.isEmpty { Text(shared(detail.sharedWith)).font(.subheadline).foregroundStyle(Ink.warn) }
          }
          .bare(EdgeInsets(top: 4, leading: 16, bottom: 4, trailing: 16))
        }
        Section {
          if detail.filesTotal == 0 { Text("Vos fichiers sont déjà dans cet état.").rowCard() }
          ForEach(detail.files, id: \.path) { FileChangeRow(file: $0).padding(.vertical, 3).rowCard() }
        } header: {
          if detail.filesTotal > 0 { SectionTitle(detail.filesTotal == 1 ? "1 fichier changera" : "\(detail.filesTotal) fichiers changeront") }
        } footer: {
          if detail.filesTotal > 0 { Note("Les lignes marquées + reviennent dans vos fichiers, les lignes marquées − en sortent.\(detail.files.count < detail.filesTotal ? " \(detail.files.count) fichiers affichés sur \(detail.filesTotal)." : "")") }
        }
        if !detail.skipped.isEmpty {
          Section { ForEach(detail.skipped, id: \.self) { Text($0).font(.footnote.monospaced()).rowCard() } } header: { Note("Trop lourds pour avoir été gardés, ces fichiers restent tels quels").textCase(nil) }
        }
        Section {
          if let commits = detail.commitsSince {
            if commits > 0 { Text(commits == 1 ? "1 commit fait depuis reste dans l’historique." : "\(commits) commits faits depuis restent dans l’historique.").font(.subheadline).bare() }
          } else { Text("Nombre de commits faits depuis : indisponible.").font(.subheadline).foregroundStyle(Ink.soft).bare() }
        }
      }
    }
    .listStyle(.insetGrouped).page()
    .navigationTitle(detail?.kind == .restore ? "Annuler un retour" : "Revenir avant cette demande").toolbarTitleDisplayMode(.inline)
    .safeAreaInset(edge: .bottom) {
      if let detail, detail.filesTotal > 0 {
        Button { isConfirming = true } label: { if isRestoring { ProgressView().frame(maxWidth: .infinity) } else { Text(refused == nil ? "Revenir à cet état" : "Réessayer").fontWeight(.semibold).frame(maxWidth: .infinity) } }
          .prominent().controlSize(.large).disabled(isRestoring || store.link != .online)
          .padding(.horizontal, 24).padding(.vertical, 10).background(Ink.page)
          .confirmationDialog("Changer vos fichiers ?", isPresented: $isConfirming, titleVisibility: .visible) {
            Button("Changer les fichiers", role: .destructive) { restore(detail) }
          } message: { Text("La conversation ne recule pas. Vous pourrez annuler ce retour.") }
      }
    }
    .task { await read() }
  }

  private func shared(_ ids: [String]) -> String {
    let names = ids.map { store.session($0)?.name ?? "Une autre session" }
    let rest = names.count == 1 ? "travaille dans le même dossier : ce qu’elle y a changé depuis sera aussi défait." : "travaillent dans le même dossier : ce qu’elles y ont changé depuis sera aussi défait."
    return "\(Format.list(names)) \(rest)"
  }

  private func read() async {
    do { (detail, failure) = (try await store.api.point(session.id, id), nil) }
    catch is CancellationError {} catch { failure = refusal(error) }
  }

  private func restore(_ detail: PointDetail) {
    Task {
      (isRestoring, refused) = (true, nil)
      defer { isRestoring = false }
      do {
        let restored = try await store.api.restore(session.id, id)
        let draft = Rewind.draft(files: detail.files.map(\.path), total: detail.filesTotal)
        let conversation = store.conversation(session.id)
        conversation.draft = Saved.added(conversation.draft, draft)
        await conversation.readPoints()
        Haptics.drop()
        done(.done(files: restored.files, undo: restored.undo.id, draft: draft))
      } catch {
        Haptics.failure()
        refused = refusal(error)
      }
    }
  }
}

private struct RestoredView: View {
  @Environment(ServerStore.self) private var store
  var session: Session
  var files: Int
  var undo: String
  var draft: String
  var close: () -> Void
  var next: (PointsSheet.Step) -> Void
  @State private var refused: Failure?
  @State private var isUndoing = false

  var body: some View {
    List {
      if let refused { Refused(failure: refused) }
      VStack(alignment: .leading, spacing: 8) {
        Text(files == 1 ? "1 fichier est revenu à l’état d’avant." : "\(files) fichiers sont revenus à l’état d’avant.").font(.headline)
        Text("Un message pour prévenir l’agent attend dans la saisie de la conversation. Il ne part que si vous l’envoyez.").font(.subheadline).foregroundStyle(Ink.soft)
      }
      .bare()
      Button { cancel() } label: { if isUndoing { ProgressView() } else { Text("Annuler ce retour") } }
        .buttonStyle(.bordered).controlSize(.large).disabled(isUndoing).bare()
    }
    .listStyle(.insetGrouped).page()
    .navigationTitle("Retour en arrière").toolbarTitleDisplayMode(.inline)
    .navigationBarBackButtonHidden()
    .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Fermer") { close() } } }
  }

  private func cancel() {
    Task {
      (isUndoing, refused) = (true, nil)
      defer { isUndoing = false }
      do {
        let restored = try await store.api.restore(session.id, undo)
        let conversation = store.conversation(session.id)
        // Le message préparé dirait désormais le contraire de ce qui est vrai.
        conversation.draft = Saved.removed(conversation.draft, draft)
        await conversation.readPoints()
        next(.undone(files: restored.files))
      } catch { refused = refusal(error) }
    }
  }
}

private struct UndoneView: View {
  var files: Int
  var close: () -> Void

  var body: some View {
    List {
      Text(files == 1 ? "Le retour est annulé, 1 fichier a repris son état." : "Le retour est annulé, \(files) fichiers ont repris leur état.").font(.headline).bare()
    }
    .listStyle(.insetGrouped).page()
    .navigationTitle("Retour en arrière").toolbarTitleDisplayMode(.inline)
    .navigationBarBackButtonHidden()
    .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Fermer") { close() } } }
  }
}
