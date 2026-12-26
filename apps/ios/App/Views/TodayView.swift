import RelayKit
import SwiftUI

/// Ce que les outils ont fait dans la journée : des faits lus dans leurs journaux, rien d'autre.
struct TodayView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  /// `nil` : aujourd'hui, même après minuit.
  @State private var chosen: String?
  @State private var digest: DayDigest?
  @State private var failure: Failure?
  @State private var opening: String?

  private var today: String { DayReport.day(.now) }
  private var day: String { chosen ?? today }

  var body: some View {
    List {
      Loaded(value: digest.flatMap { $0.day == day ? $0 : nil }, failure: failure, retry: read) { digest in
        if digest.projects.isEmpty, digest.elsewhere.isEmpty, digest.routines.isEmpty, digest.accounts.isEmpty {
          Quiet(title: "Rien ce jour-là", message: "Aucune conversation, aucun commit et aucune tâche programmée.").bare()
        }
        ForEach(digest.projects, id: \.path) { project in
          Section {
            ForEach(project.conversations, id: \.conversationId) { row($0) }
            ForEach(project.commits, id: \.hash) { commit in
              HStack(alignment: .firstTextBaseline, spacing: 12) {
                Text(Planning.hour(ms: commit.committedAtMs)).monospacedDigit().foregroundStyle(Ink.soft)
                Text(commit.subject)
              }
              .font(.subheadline)
              .accessibilityElement(children: .combine)
              .accessibilityLabel("Commit à \(Planning.hour(ms: commit.committedAtMs)) : \(commit.subject)")
              .rowCard()
            }
            if project.commitsTotal > project.commits.count {
              Text(Format.plural(project.commitsTotal - project.commits.count, "autre commit", "autres commits")).font(.subheadline).foregroundStyle(Ink.soft).rowCard()
            }
          } header: { SectionTitle(project.name) }
        }
        if !digest.elsewhere.isEmpty {
          Section { ForEach(digest.elsewhere, id: \.conversationId) { row($0) } } header: { SectionTitle("Hors projet") }
        }
        if !digest.routines.isEmpty {
          Section {
            ForEach(digest.routines, id: \.run.id) { passage in
              Button {
                if let session = passage.run.sessionId, store.session(session) != nil { model.paths[model.tab, default: []].append(.session(session)) }
                else { model.paths[model.tab, default: []].append(.routine(passage.routineId)) }
              } label: {
                VStack(alignment: .leading, spacing: 2) {
                  Text(passage.name).font(.body.weight(.semibold))
                  Text("\(Planning.hour(ms: passage.run.atMs)), \(Planning.outcome(passage.run))").font(.subheadline).foregroundStyle(passage.run.tint)
                }
                .frame(maxWidth: .infinity, alignment: .leading).contentShape(.rect)
              }
              .buttonStyle(.plain).rowCard()
            }
          } header: { SectionTitle("Tâches programmées") }
        }
        if !digest.accounts.isEmpty {
          Section {
            ForEach(digest.accounts, id: \.accountId) { spent in
              let account = store.accounts?.accounts.first { $0.id == spent.accountId }
              LabeledContent(account.map { "\($0.tool.name), \($0.default ? "Principal" : $0.label)" } ?? "Compte retiré", value: "\(Format.count(spent.usage.input + spent.usage.output + spent.usage.cacheRead + spent.usage.cacheWrite)) jetons")
                .rowCard()
            }
          } header: { SectionTitle("Consommation") }
        }
      }
    }
    .listStyle(.insetGrouped).page()
    .navigationTitle(DayReport.title(day)).toolbarTitleDisplayMode(.inline)
    .toolbarVisibility(.hidden, for: .tabBar)
    .toolbar {
      ToolbarItemGroup(placement: .topBarTrailing) {
        Button("Jour précédent", systemImage: "chevron.left") { move(-1) }
        Button("Jour suivant", systemImage: "chevron.right") { move(1) }.disabled(chosen == nil)
      }
    }
    .refreshable { await read() }
    // Une session ouverte ou terminée change ce qu'une ligne doit faire.
    .task(id: Reading(day: day, sessions: store.sessions?.map(\.id) ?? [], link: store.link == .online)) {
      if store.accounts == nil { await store.read(.accounts) }
      while !Task.isCancelled {
        await read()
        // Rien ne signale un commit : la journée en cours se relit.
        guard chosen == nil else { return }
        try? await Task.sleep(for: .seconds(30))
      }
    }
  }

  private struct Reading: Hashable {
    var day: String
    var sessions: [String]
    var link: Bool
  }

  private func row(_ conversation: DigestConversation) -> some View {
    Button { open(conversation) } label: {
      VStack(alignment: .leading, spacing: 4) {
        HStack(alignment: .firstTextBaseline) {
          Text(conversation.name ?? "Conversation sans nom").font(.body.weight(.semibold)).lineLimit(2)
          Spacer(minLength: 8)
          if opening == conversation.conversationId { ProgressView() } else {
            Text(conversation.state.words).font(.subheadline).foregroundStyle(conversation.state == .waiting ? Ink.warn : Ink.soft)
          }
        }
        // Une conversation sans nom porte sa première demande : ne pas la dire deux fois.
        if let asked = conversation.asked, asked != conversation.name { said("Demande", asked) }
        if let answered = conversation.answered { said("Réponse", answered) }
      }
      .padding(.vertical, 2)
      .contentShape(.rect)
    }
    .buttonStyle(.plain)
    .accessibilityElement(children: .combine)
    .accessibilityHint("Ouvre la conversation")
    .rowCard()
  }

  private func said(_ who: String, _ text: String) -> some View {
    Text("\(Text(who).foregroundStyle(Ink.soft))  \(text)").font(.subheadline).lineLimit(2)
  }

  private func move(_ step: Int) {
    let next = DayReport.shift(day, by: step)
    failure = nil
    chosen = next >= today ? nil : next
  }

  private func read() async {
    let wanted = day
    do {
      let next = try await store.api.digest(day: wanted, timezone: TimeZone.current.identifier)
      if wanted == day { (digest, failure) = (next, nil) }
    } catch is CancellationError {} catch { if wanted == day { failure = error as? Failure ?? .offline } }
  }

  private func open(_ conversation: DigestConversation) {
    // La session notée dans le résumé a pu être terminée depuis : la conversation se rouvre alors.
    if let id = conversation.sessionId, store.session(id) != nil { return model.paths[model.tab, default: []].append(.session(id)) }
    guard opening == nil else { return }
    Task {
      opening = conversation.conversationId
      await model.reopen(OpenConversation(accountId: conversation.accountId, conversationId: conversation.conversationId, kind: conversation.kind), in: store)
      opening = nil
    }
  }
}

extension DigestState {
  var words: String {
    switch self {
    case .working: "travaille"
    case .waiting: "attend votre réponse"
    case .limited: "limite atteinte"
    case .done: "terminé"
    case .unknown: "état indisponible"
    }
  }
}
