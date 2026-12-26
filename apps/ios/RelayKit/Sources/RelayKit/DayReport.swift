import Foundation

/// Le jour du résumé : son nom, et le jour d'avant ou d'après.
public enum DayReport {
  static let weekdays = ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"]
  static let months = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"]

  /// `2027-01-03`, dans le fuseau de l'iPhone.
  public static func day(_ date: Date, zone: TimeZone = .current) -> String {
    let parts = Format.calendar(zone).dateComponents([.year, .month, .day], from: date)
    func two(_ value: Int) -> String { value < 10 ? "0\(value)" : "\(value)" }
    return "\(parts.year ?? 0)-\(two(parts.month ?? 1))-\(two(parts.day ?? 1))"
  }

  /// Midi : un changement d'heure ne fait pas sauter de jour.
  private static func noon(_ day: String, _ zone: TimeZone) -> Date? {
    let parts = day.split(separator: "-").compactMap { Int($0) }
    guard parts.count == 3 else { return nil }
    return Format.calendar(zone).date(from: DateComponents(year: parts[0], month: parts[1], day: parts[2], hour: 12))
  }

  public static func shift(_ day: String, by step: Int, zone: TimeZone = .current) -> String {
    guard let date = noon(day, zone), let moved = Format.calendar(zone).date(byAdding: .day, value: step, to: date) else { return day }
    return self.day(moved, zone: zone)
  }

  /// « Samedi 26 décembre », avec l'année quand ce n'est pas celle en cours.
  public static func title(_ day: String, now: Date = .now, zone: TimeZone = .current) -> String {
    guard let date = noon(day, zone) else { return day }
    let name = weekdays[Format.calendar(zone).component(.weekday, from: date) - 1]
    return "\(name.prefix(1).uppercased())\(name.dropFirst()) \(Planning.day(ms: Format.ms(date), now: now, zone: zone))"
  }
}
