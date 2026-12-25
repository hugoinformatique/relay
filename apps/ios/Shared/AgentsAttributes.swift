import ActivityKit
import Foundation
import RelayKit

/// L'activité en direct d'un serveur : une seule pour tous ses agents. L'agent la nomme dans ses envois
/// (`attributes-type`), son nom et ses champs font donc partie du contrat.
nonisolated struct AgentsAttributes: ActivityAttributes {
  struct ContentState: Codable, Hashable {
    /// Appareil dont la clé ouvre ce contenu.
    var link: String
    /// Secondes depuis 1970.
    var at: Int
    /// `Live` chiffré : Apple le transporte sans pouvoir le lire.
    var sealed: String
    /// Ce que devient une réponse donnée depuis l'île. Jamais envoyé par l'agent.
    var reply: Reply?
  }

  enum Reply: Codable, Hashable {
    case sending(String)
    case failed(String)
  }

  var link: String
}

nonisolated extension AgentsAttributes.ContentState {
  init?(_ live: Live, link: String, reply: AgentsAttributes.Reply? = nil) {
    guard let sealed = try? Vault.seal(link)?.close(live) else { return nil }
    self.init(link: link, at: live.atMs / 1000, sealed: sealed, reply: reply)
  }

  var live: Live? { try? Vault.seal(link)?.open(sealed) }
}

/// L'activité affichée par le système, vue de l'app.
nonisolated enum Island {
  /// Au-delà, l'état affiché se présente comme ancien.
  static let staleAfter: TimeInterval = 12 * 60

  static func content(_ live: Live, _ link: String, reply: AgentsAttributes.Reply? = nil) -> ActivityContent<AgentsAttributes.ContentState>? {
    AgentsAttributes.ContentState(live, link: link, reply: reply).map {
      ActivityContent(state: $0, staleDate: .now.addingTimeInterval(staleAfter), relevanceScore: live.waiting > 0 ? 100 : 50)
    }
  }

  static func activities(_ link: String) -> [Activity<AgentsAttributes>] {
    Activity<AgentsAttributes>.activities.filter { $0.attributes.link == link && ($0.activityState == .active || $0.activityState == .stale) }
  }

  static func update(_ live: Live, _ link: String, reply: AgentsAttributes.Reply? = nil) async {
    guard let content = content(live, link, reply: reply) else { return }
    for activity in activities(link) { await activity.update(content) }
  }

  /// Annote l'état affiché, sans attendre le serveur.
  static func note(_ reply: AgentsAttributes.Reply?, _ link: String) async {
    for activity in activities(link) {
      var state = activity.content.state
      state.reply = reply
      await activity.update(ActivityContent(state: state, staleDate: activity.content.staleDate, relevanceScore: 100))
    }
  }

  static func end(_ link: String, live: Live? = nil, after: TimeInterval = 0) async {
    for activity in activities(link) {
      await activity.end(live.flatMap { content($0, link) }, dismissalPolicy: after == 0 ? .immediate : .after(.now.addingTimeInterval(after)))
    }
  }
}
