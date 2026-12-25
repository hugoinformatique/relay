import Foundation
import RelayKit

/// Dernier état lu par l'app, pour les widgets et les raccourcis quand le serveur ne répond pas.
nonisolated enum Snapshot {
  static var live: Live? {
    get { Vault.shared.data(forKey: "lastLive").flatMap { try? RelayAPI.decode(from: $0) } }
    set { Vault.shared.set(try? JSONEncoder().encode(newValue), forKey: "lastLive") }
  }

  static var quotas: [Quota] {
    get { Vault.shared.data(forKey: "lastQuotas").flatMap { try? JSONDecoder().decode([Quota].self, from: $0) } ?? [] }
    set { Vault.shared.set(try? JSONEncoder().encode(newValue), forKey: "lastQuotas") }
  }
}

/// Ce qui reste à un compte, prêt à dessiner.
nonisolated struct Quota: Codable, Hashable, Sendable, Identifiable {
  struct Window: Codable, Hashable, Sendable {
    var minutes: Int
    var used: Double
    var resetsAtMs: Int?
    var name: String { minutes == Advisor.fiveHours ? "5 heures" : "7 jours" }
    var short: String { minutes == Advisor.fiveHours ? "5 h" : "7 j" }
    var rest: Double { max(0, 100 - used) }
  }

  var id: String
  var name: String
  var tool: ToolId
  var windows: [Window]
  var advised: Bool

  /// La fenêtre qui arrêtera le compte la première.
  var tightest: Window? { windows.min { $0.rest < $1.rest } }

  static func read(_ accounts: Accounts, _ usage: Usage, advised: Set<String>, nowMs: Int) -> [Quota] {
    let connected = accounts.accounts.filter { $0.login != .loggedOut }
    return connected.map { account in
      let windows = Advisor.reading(usage.accounts.first { $0.accountId == account.id }, nowMs: nowMs)
        .map { Window(minutes: $0.minutes, used: $0.used, resetsAtMs: $0.resetsAtMs) }
      let isAlone = connected.count { $0.tool == account.tool } == 1
      let name = isAlone ? account.tool.name : account.default ? "Principal" : account.label
      return Quota(id: account.id, name: name, tool: account.tool, windows: windows, advised: advised.contains(account.id))
    }
  }
}
