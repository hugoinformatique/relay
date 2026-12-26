import RelayKit
import UserNotifications

/// Le rappel du soir : une notification locale, à l'heure choisie, tant qu'il est allumé. Elle ne promet rien
/// et ne contient rien de la journée.
enum DailyReminder {
  static let key = "dailyReminder"
  static let timeKey = "dailyReminderMinutes"
  /// Marque portée par la notification : la toucher ouvre le résumé du jour.
  static let info = "today"
  static let evening = 18 * 60

  /// Efface la précédente et, s'il est allumé, pose la nouvelle. Faux si iOS la refuse.
  @discardableResult static func schedule(_ isOn: Bool, minutes: Int) async -> Bool {
    let center = UNUserNotificationCenter.current()
    center.removePendingNotificationRequests(withIdentifiers: [key])
    guard isOn else { return true }
    let content = UNMutableNotificationContent()
    content.title = "Relay"
    content.body = "Votre journée est prête à relire"
    content.sound = .default
    content.userInfo = [info: true]
    let trigger = UNCalendarNotificationTrigger(dateMatching: DateComponents(hour: minutes / 60, minute: minutes % 60), repeats: true)
    return (try? await center.add(UNNotificationRequest(identifier: key, content: content, trigger: trigger))) != nil
  }
}
