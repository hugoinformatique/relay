import Foundation

/// Les tâches programmées dites avec les mots de l'app Mac, et le calcul de leur prochain passage.
public enum Planning {
  public static let week: [Weekday] = [.monday, .tuesday, .wednesday, .thursday, .friday, .saturday, .sunday]
  public static let dayNames = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"]

  /// `09:05` se lit « 9:05 ».
  public static func clock(_ at: String) -> String { at.hasPrefix("0") ? String(at.dropFirst()) : at }

  public static func hour(ms: Int, zone: TimeZone = .current) -> String {
    let parts = Format.calendar(zone).dateComponents([.hour, .minute], from: Format.date(ms: ms))
    let minute = parts.minute ?? 0
    return "\(parts.hour ?? 0):\(minute < 10 ? "0" : "")\(minute)"
  }

  /// « 3 janvier », « 1er mars 2028 ».
  public static func day(ms: Int, now: Date = .now, zone: TimeZone = .current) -> String {
    let calendar = Format.calendar(zone)
    let parts = calendar.dateComponents([.day, .month, .year], from: Format.date(ms: ms))
    let number = parts.day == 1 ? "1er" : "\(parts.day ?? 0)"
    let year = parts.year == calendar.component(.year, from: now) ? "" : " \(parts.year ?? 0)"
    return "\(number) \(DayReport.months[(parts.month ?? 1) - 1])\(year)"
  }

  /// « aujourd’hui à 9:00 », « demain à 9:00 », « le vendredi 1er janvier à 9:00 ».
  public static func moment(ms: Int, now: Date = .now, zone: TimeZone = .current) -> String {
    let calendar = Format.calendar(zone)
    let date = Format.date(ms: ms)
    let days = calendar.dateComponents([.day], from: calendar.startOfDay(for: now), to: calendar.startOfDay(for: date)).day ?? 0
    let at = hour(ms: ms, zone: zone)
    return switch days {
    case 0: "aujourd’hui à \(at)"
    case 1: "demain à \(at)"
    case -1: "hier à \(at)"
    default: "le \(DayReport.weekdays[calendar.component(.weekday, from: date) - 1]) \(day(ms: ms, now: now, zone: zone)) à \(at)"
    }
  }

  /// « tous les jours à 9:00 », « le lundi et le jeudi à 18:30 », « le 1er du mois à 8:00 ».
  public static func text(_ rhythm: Rhythm, now: Date = .now, zone: TimeZone = .current) -> String {
    switch rhythm {
    case .once(let once):
      return "une fois le \(day(ms: once.atMs, now: now, zone: zone)) à \(hour(ms: once.atMs, zone: zone))"
    case .monthly(let monthly):
      return "le \(monthly.day == 1 ? "1er" : "\(monthly.day)") du mois à \(clock(monthly.at))"
    case .weekly(let weekly):
      let chosen = week.filter(weekly.days.contains)
      let at = clock(weekly.at)
      if chosen.count == 7 { return "tous les jours à \(at)" }
      if chosen.count == 5, chosen.last == .friday { return "du lundi au vendredi à \(at)" }
      return "\(Format.list(chosen.map { "le \(dayNames[week.firstIndex(of: $0) ?? 0])" })) à \(at)"
    case .unknown: return "rythme indisponible"
    }
  }

  /// Premier passage après `now`, à l'heure de ce fuseau. `nil` s'il n'y en a pas.
  public static func next(_ rhythm: Rhythm, now: Date = .now, zone: TimeZone = .current) -> Int? {
    let calendar = Format.calendar(zone)
    let at: String
    switch rhythm {
    case .once(let once): return once.atMs > Format.ms(now) ? once.atMs : nil
    case .weekly(let weekly): at = weekly.at
    case .monthly(let monthly): at = monthly.at
    case .unknown: return nil
    }
    let time = at.split(separator: ":").compactMap { Int($0) }
    guard time.count == 2 else { return nil }
    let start = calendar.startOfDay(for: now)
    for ahead in 0..<70 {
      guard let date = calendar.date(byAdding: .day, value: ahead, to: start) else { continue }
      let wanted: Bool
      switch rhythm {
      case .weekly(let weekly):
        wanted = weekly.days.contains(week[(calendar.component(.weekday, from: date) + 5) % 7])
      case .monthly(let monthly):
        // Un mois plus court passe son dernier jour.
        let length = calendar.range(of: .day, in: .month, for: date)?.count ?? 31
        wanted = calendar.component(.day, from: date) == min(monthly.day, length)
      default: wanted = false
      }
      if wanted, let found = calendar.date(bySettingHour: time[0], minute: time[1], second: 0, of: date), found > now { return Format.ms(found) }
    }
    return nil
  }

  private static let outcomes: [RoutineOutcome: String] = [
    .running: "En cours", .waiting: "Attend votre réponse", .done: "Terminé", .failed: "Échec",
    .limited: "Limite du compte atteinte, la demande repartira à son retour", .skipped: "Passage manqué",
  ]

  private static let reasons = [
    "server_off": "le serveur était éteint",
    "still_running": "le passage précédent durait encore",
    "agent_restarted": "l’agent a redémarré pendant le lancement",
    "session_closed": "la session a été fermée avant la fin",
    "session_interrupted": "la session a été interrompue",
    "tool_closed": "l’outil s’est fermé avant la fin",
    "tool_too_old": "l’outil est trop ancien",
    "send_failed": "la demande n’a pas pu être envoyée",
    "stopped": "l’outil a été arrêté à la main",
    "not_sent": "l’outil n’a rien reçu",
    "tool_error": "le tour s’est terminé sur une erreur",
    "tool_not_installed": "l’outil n’est pas installé",
    "tool_updating": "l’outil était en cours de mise à jour",
    "account_not_found": "le compte a été retiré",
    "folder_not_found": "le dossier n’existe plus",
    "branch_in_use": "la branche de la copie est ouverte ailleurs",
  ]

  /// La raison d'un passage, même pour un code que cette app ne connaît pas.
  public static func reason(_ code: String) -> String {
    reasons[code] ?? Failure.words[code]?.0 ?? "cause non précisée, code \(code)"
  }

  /// Ce qu'un passage a donné, avec sa raison.
  public static func outcome(_ run: RoutineRun) -> String {
    let said = outcomes[run.outcome] ?? "État indisponible"
    return run.reason.map { "\(said) : \(reason($0))" } ?? said
  }
}

extension Routine {
  /// Les réglages d'une tâche existante, tels que l'agent les attend.
  public var settings: RoutineSettings {
    RoutineSettings(accountId: accountId, copy: copy, cwd: cwd, enabled: enabled, kind: kind, name: name, rhythm: rhythm, text: text, timezone: timezone)
  }
}
