import RelayKit
import SwiftUI

/// La dernière réponse du serveur, avec les mots qui l'ont demandée : une réponse en retard n'est jamais
/// montrée pour d'autres mots.
struct SearchAnswer {
  var words: String
  var result: Result<SearchResults, Failure>
}

private func wanted(_ typed: String) -> String { typed.trimmingCharacters(in: .whitespacesAndNewlines) }

/// La recherche sur le serveur, posée sur la liste entière : sur ses sections, chacune la relancerait.
struct ConversationSearch: ViewModifier {
  @Environment(ServerStore.self) private var store
  var typed: String
  @Binding var answer: SearchAnswer?

  func body(content: Content) -> some View {
    content.task(id: wanted(typed)) {
      let words = wanted(typed)
      guard store.can("search"), words.count >= 3 else { return }
      // Le temps de finir un mot avant de faire lire tous les journaux.
      try? await Task.sleep(for: .milliseconds(300))
      guard !Task.isCancelled else { return }
      do {
        let found = try await store.api.search(words)
        answer = SearchAnswer(words: words, result: .success(found))
      } catch is CancellationError {} catch { if !Task.isCancelled { answer = SearchAnswer(words: words, result: .failure(error as? Failure ?? .offline)) } }
    }
  }
}

/// Ce que la recherche trouve sous l'accueil : les sessions ouvertes, tout de suite, puis les mots des
/// conversations, passées comprises.
struct SearchResultsList: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  var typed: String
  var answer: SearchAnswer?
  @State private var opening: String?

  private var words: String { wanted(typed) }
  private var asksServer: Bool { store.can("search") && words.count >= 3 }

  private var local: [Session] {
    let parts = words.split(separator: " ")
    return (store.sessions ?? []).filter { session in
      let text = "\(session.name) \(session.place) \(session.title ?? "") \(session.toolLabel(store.assistants))"
      return parts.allSatisfy { text.localizedStandardContains($0) }
    }
  }

  var body: some View {
    if !local.isEmpty {
      Section {
        ForEach(local) { session in NavigationLink(value: Route.session(session.id)) { SessionRow(session: session, line: store.line(session.id)) }.rowCard() }
      } header: { SectionTitle("Sessions") }
    }
    if asksServer {
      Section {
        switch answer.flatMap({ $0.words == words ? $0.result : nil }) {
        case .success(let results)?:
          if results.conversations.isEmpty { Text("Aucune conversation ne contient ces mots").foregroundStyle(Ink.soft).rowCard() }
          ForEach(results.conversations, id: \.conversationId) { row($0).rowCard() }
        case .failure(let failure)?: FailureView(failure: failure).bare()
        case nil: HStack(spacing: 8) { ProgressView(); Text("Recherche dans les conversations").foregroundStyle(Ink.soft) }.rowCard()
        }
      } header: { SectionTitle("Dans les conversations") } footer: {
        if case .success(let results)? = answer?.result, results.partial { Note("Les plus anciennes n’ont pas été lues") }
      }
    } else if local.isEmpty {
      Quiet(title: "Aucune session ne correspond", message: store.can("search") ? "À partir de trois lettres, les conversations sont lues aussi." : "Essayez un autre mot.").bare()
    }
  }

  private func row(_ found: FoundConversation) -> some View {
    Button { open(found) } label: {
      VStack(alignment: .leading, spacing: 4) {
        HStack(alignment: .firstTextBaseline) {
          Text(found.name ?? "Conversation sans nom").font(.body.weight(.semibold)).lineLimit(2)
          Spacer(minLength: 8)
          if opening == found.conversationId { ProgressView() }
        }
        Text("\(found.kind.toolName), \(place(found)), \(found.lastAtMs.map { Format.ago(ms: $0) } ?? "date indisponible")").font(.subheadline).foregroundStyle(Ink.soft).lineLimit(2)
        if let hit = found.hits.first { Text(excerpt(hit)).font(.subheadline).lineLimit(3) }
      }
      .frame(maxWidth: .infinity, alignment: .leading)
      .padding(.vertical, 2)
      .contentShape(.rect)
    }
    .buttonStyle(.plain)
    .accessibilityElement(children: .combine)
    .accessibilityHint(found.sessionId.flatMap(store.session) == nil ? "Rouvre la conversation" : "Ouvre la session")
  }

  private func place(_ found: FoundConversation) -> String {
    let folder = found.projectPath ?? found.folder
    return store.projects?.first { $0.path == folder }?.name ?? folder.map { Format.name(of: $0) } ?? "dossier indisponible"
  }

  /// Le mot trouvé ressort, et reste visible sur un écran étroit.
  private func excerpt(_ hit: SearchHit) -> AttributedString {
    // Les sauts de ligne d'une réponse feraient des trous dans l'extrait.
    func flat(_ text: some StringProtocol) -> String { text.split(separator: "\n").joined(separator: " ") + (text.last == "\n" ? " " : "") }
    let before = flat(hit.before.count > 40 ? "…\(hit.before.suffix(40))" : hit.before)
    var text = AttributedString("\(hit.speaker == .user ? "Vous" : "L’agent") : ")
    text.foregroundColor = Ink.soft
    var matched = AttributedString(hit.matched)
    matched.font = .subheadline.weight(.bold)
    matched.backgroundColor = Ink.accent.opacity(0.2)
    return text + AttributedString(before) + matched + AttributedString(flat(hit.after))
  }

  private func open(_ found: FoundConversation) {
    if let id = found.sessionId, store.session(id) != nil { return model.show(session: id) }
    guard opening == nil else { return }
    Task {
      opening = found.conversationId
      await model.reopen(OpenConversation(accountId: found.accountId, conversationId: found.conversationId, kind: found.kind), in: store)
      opening = nil
    }
  }
}
