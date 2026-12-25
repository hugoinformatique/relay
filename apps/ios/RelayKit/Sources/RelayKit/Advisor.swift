import Foundation

/// Quel compte conseiller. Mêmes règles que l'app Mac (`features/usage/advice.ts`) : ce qui serait perdu
/// avant un renouvellement passe d'abord, puis le plus de marge ; un compte à sa limite vient en dernier.
public enum Advisor {
  public static let fiveHours = 300
  public static let sevenDays = 10_080
  static let windows = [fiveHours, sevenDays]
  /// Reste qu'un compte doit garder sur chaque fenêtre pour être conseillé sans réserve.
  static let comfort = [fiveHours: 15.0, sevenDays: 10.0]
  static let weight = [fiveHours: 1.0, sevenDays: 2.0]
  /// Une échéance presse dans le dernier cinquième de sa fenêtre, s'il y reste de quoi faire.
  static let soon = 0.2
  static let worth = 30.0

  public struct Window: Hashable, Sendable {
    public var minutes: Int
    public var used: Double
    /// Inconnue après un renouvellement, ou quand l'outil ne l'a pas dite.
    public var resetsAtMs: Int?
    public var renewed: Bool
    public var rest: Double { max(0, 100 - used) }
  }

  public struct Candidate: Sendable {
    public var account: Account
    public var usage: AccountUsage?
    /// Une session de ce compte vient d'être refusée, limite atteinte.
    public var refused: Bool
    public init(account: Account, usage: AccountUsage?, refused: Bool = false) {
      (self.account, self.usage, self.refused) = (account, usage, refused)
    }
  }

  public enum Reason: Hashable, Sendable {
    case expiring(minutes: Int, resetsAtMs: Int, rest: Double)
    case room(Double)
    case least(Double)
    case unknown
    case blocked(untilMs: Int?)
  }

  public struct Advice: Hashable, Sendable {
    public var accountId: String
    public var reason: Reason
    /// Tous les autres comptes connectés sont à leur limite.
    public var only = false
  }

  /// Ce que l'on sait des deux fenêtres d'un compte. Une fenêtre absente est inconnue.
  public static func reading(_ usage: AccountUsage?, nowMs: Int) -> [Window] {
    windows.compactMap { minutes in
      let limit = usage?.rateLimits?.limits.first { $0.windowMinutes == minutes }
      let passed = limit?.resetsAtMs.map { $0 <= nowMs } ?? false
      if let limit, !passed {
        return Window(minutes: minutes, used: limit.usedPercent, resetsAtMs: limit.resetsAtMs, renewed: false)
      }
      let renewed = passed || usage?.renewedMinutes.contains(minutes) == true
      return renewed ? Window(minutes: minutes, used: 0, resetsAtMs: nil, renewed: true) : nil
    }
  }

  private struct Seen {
    var candidate: Candidate
    var windows: [Window]
    var least: Double { windows.map(\.rest).min() ?? 0 }
    var id: String { candidate.account.id }
    var isDefault: Bool { candidate.account.default }
  }

  /// `nil` : pas de limite atteinte. Sinon le retour du compte, quand il est connu.
  public static func limit(_ windows: [Window], refused: Bool) -> Int?? {
    let full = windows.filter { $0.used >= 100 }
    if full.isEmpty { return refused && !windows.contains { $0.renewed } ? .some(nil) : nil }
    let hours = full.compactMap(\.resetsAtMs)
    return .some(hours.count == full.count ? hours.max() : nil)
  }

  /// Le plus de marge d'abord. À moins d'un point près : le compte par défaut, puis la liste.
  private static func byRoom(_ pool: [Seen]) -> [Seen] {
    var (left, sorted) = (pool, [Seen]())
    while let best = left.map(\.least).max() {
      let tied = left.filter { best - $0.least < 1 }
      let next = tied.first(where: \.isDefault) ?? tied[0]
      left.removeAll { $0.id == next.id }
      sorted.append(next)
    }
    return sorted
  }

  private static func urgency(_ windows: [Window], nowMs: Int) -> (value: Double, window: Window)? {
    windows.compactMap { window -> (value: Double, window: Window)? in
      guard let resets = window.resetsAtMs, window.rest >= worth else { return nil }
      let span = soon * Double(window.minutes) * 60_000
      let value = window.rest * (1 - Double(resets - nowMs) / span) * weight[window.minutes, default: 1]
      return value > 0 ? (value, window) : nil
    }.max { $0.value < $1.value }
  }

  /// Les comptes connectés, du plus conseillé au moins conseillé.
  public static func rank(_ candidates: [Candidate], nowMs: Int) -> [Advice] {
    let seen = candidates.filter { $0.account.login != .loggedOut }
      .map { Seen(candidate: $0, windows: reading($0.usage, nowMs: nowMs)) }
    var (blocked, open): ([(Seen, Int?)], [Seen]) = ([], [])
    for item in seen {
      if let until = limit(item.windows, refused: item.candidate.refused) { blocked.append((item, until)) } else { open.append(item) }
    }
    blocked.sort { ($0.1 ?? .max) < ($1.1 ?? .max) }
    let measured = open.filter { !$0.windows.isEmpty }
    let easy = measured.filter { $0.windows.allSatisfy { $0.rest >= comfort[$0.minutes, default: 0] } }
    let urgent = easy.compactMap { item in urgency(item.windows, nowMs: nowMs).map { (item, $0) } }
      .sorted { $0.1.value == $1.1.value ? $0.0.isDefault && !$1.0.isDefault : $0.1.value > $1.1.value }
    let pressing = Set(urgent.map(\.0.id))
    let comfortable = Set(easy.map(\.id))
    return urgent.map { Advice(accountId: $0.id, reason: .expiring(minutes: $1.window.minutes, resetsAtMs: $1.window.resetsAtMs ?? nowMs, rest: $1.window.rest)) }
      + byRoom(easy.filter { !pressing.contains($0.id) }).map { Advice(accountId: $0.id, reason: .room($0.least)) }
      + byRoom(measured.filter { !comfortable.contains($0.id) }).map { Advice(accountId: $0.id, reason: .least($0.least)) }
      + open.filter { $0.windows.isEmpty }.map { Advice(accountId: $0.id, reason: .unknown) }
      + blocked.map { Advice(accountId: $0.0.id, reason: .blocked(untilMs: $0.1)) }
  }

  /// Le compte à conseiller parmi ceux d'un outil. Rien sans choix à faire ni donnée pour le faire.
  public static func advise(_ candidates: [Candidate], nowMs: Int) -> Advice? {
    let connected = candidates.filter { $0.account.login != .loggedOut }
    let informed = connected.contains { $0.refused || !reading($0.usage, nowMs: nowMs).isEmpty }
    guard connected.count >= 2, informed else { return nil }
    let ranked = rank(connected, nowMs: nowMs)
    guard var first = ranked.first else { return nil }
    func isBlocked(_ advice: Advice) -> Bool { if case .blocked = advice.reason { true } else { false } }
    first.only = !isBlocked(first) && ranked.dropFirst().allSatisfy(isBlocked)
    return first
  }
}
