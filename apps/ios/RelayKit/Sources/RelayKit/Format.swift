import Foundation

/// Nombres, durées et dates, écrits comme dans l'app Mac.
public enum Format {
  /// « 8 s », « 1 min 12 », « 2 h 05 ».
  public static func lasting(ms: Int) -> String {
    let seconds = max(0, Int((Double(ms) / 1000).rounded()))
    func two(_ value: Int) -> String { value < 10 ? "0\(value)" : "\(value)" }
    if seconds < 60 { return "\(seconds) s" }
    let minutes = seconds / 60
    if minutes < 60 { return "\(minutes) min \(two(seconds % 60))" }
    return "\(minutes / 60) h \(two(minutes % 60))"
  }

  /// « 940 », « 388 k », « 1,2 M ». Une décimale sous 10, aucune au-delà.
  public static func count(_ value: Int) -> String {
    func scaled(_ size: Double, _ unit: String) -> String {
      let amount = Double(value) / size
      let tenths = Int((amount * 10).rounded())
      let text = amount < 10 && tenths % 10 != 0 && tenths < 100 ? "\(tenths / 10),\(tenths % 10)" : "\(Int(amount.rounded()))"
      return "\(text)\u{a0}\(unit)"
    }
    if value < 1000 { return "\(value)" }
    if value < 999_500 { return scaled(1e3, "k") }
    if value < 999_500_000 { return scaled(1e6, "M") }
    return scaled(1e9, "Md")
  }

  public static func percent(_ value: Double) -> String { "\(Int(value.rounded()))\u{a0}%" }

  /// Arrondit vers le bas pour ne jamais annoncer plus que ce qui reste.
  public static func gigabytes(_ bytes: Int) -> String {
    let tenths = Int(Double(bytes) / 1_073_741_824 * 10)
    return tenths % 10 == 0 ? "\(tenths / 10)\u{a0}Go" : "\(tenths / 10),\(tenths % 10)\u{a0}Go"
  }

  public static func date(ms: Int) -> Date { Date(timeIntervalSince1970: Double(ms) / 1000) }
  public static func ms(_ date: Date) -> Int { Int(date.timeIntervalSince1970 * 1000) }

  static let french = Locale(identifier: "fr_FR")

  static func calendar(_ zone: TimeZone) -> Calendar {
    var calendar = Calendar(identifier: .gregorian)
    (calendar.locale, calendar.timeZone) = (french, zone)
    return calendar
  }

  private static func days(from start: Date, to end: Date, _ calendar: Calendar) -> Int {
    calendar.dateComponents([.day], from: calendar.startOfDay(for: start), to: calendar.startOfDay(for: end)).day ?? 0
  }

  private static func text(_ date: Date, _ pattern: String, _ zone: TimeZone) -> String {
    let format = DateFormatter()
    (format.locale, format.timeZone, format.dateFormat) = (french, zone, pattern)
    return format.string(from: date)
  }

  /// « à l’instant », « 12 min », « 3 h », « hier », « 4 déc. ».
  public static func ago(ms: Int, now: Date = .now, zone: TimeZone = .current) -> String {
    let date = date(ms: ms)
    let minutes = Int(now.timeIntervalSince(date) / 60)
    if minutes < 1 { return "à l’instant" }
    if minutes < 60 { return "\(minutes)\u{a0}min" }
    return switch days(from: date, to: now, calendar(zone)) {
    case 0: "\(minutes / 60)\u{a0}h"
    case 1: "hier"
    default: text(date, "d MMM", zone)
    }
  }

  /// « à 18:40 », « demain à 09:00 », « jeudi à 09:00 », « 4 janv. à 09:00 ».
  public static func when(ms: Int, now: Date = .now, zone: TimeZone = .current) -> String {
    let date = date(ms: ms)
    let hour = "à \(text(date, "HH:mm", zone))"
    return switch days(from: now, to: date, calendar(zone)) {
    case 0: hour
    case 1: "demain \(hour)"
    case 2...6: "\(text(date, "EEEE", zone)) \(hour)"
    case -1: "hier \(hour)"
    default: "\(text(date, "d MMM", zone)) \(hour)"
    }
  }

  /// Le même moment en tête de ligne : « Aujourd’hui à 18:40 », « Hier à 09:12 ».
  public static func moment(ms: Int, now: Date = .now, zone: TimeZone = .current) -> String {
    let said = when(ms: ms, now: now, zone: zone)
    return said.hasPrefix("à ") ? "Aujourd’hui \(said)" : opening(said)
  }

  /// Avec une majuscule, pour ouvrir une ligne.
  public static func opening(_ text: String) -> String { text.prefix(1).uppercased() + text.dropFirst() }

  /// Dernier élément d'un chemin.
  public static func name(of path: String) -> String { path.split(separator: "/").last.map(String.init) ?? path }

  public static func plural(_ count: Int, _ one: String, _ many: String) -> String { "\(count)\u{a0}\(count < 2 ? one : many)" }

  /// « Camille, Noé et Lina ».
  public static func list(_ names: [String]) -> String {
    names.count < 2 ? names.first ?? "" : "\(names.dropLast().joined(separator: ", ")) et \(names[names.count - 1])"
  }
}
