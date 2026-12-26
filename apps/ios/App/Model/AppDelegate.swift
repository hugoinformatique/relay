import RelayKit
import UIKit
import UserNotifications

/// Ce que seul un délégué reçoit : le jeton des notifications, leurs boutons et les réveils silencieux.
final class AppDelegate: NSObject, UIApplicationDelegate, UNUserNotificationCenterDelegate {
  func application(_ application: UIApplication, didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
    let center = UNUserNotificationCenter.current()
    center.delegate = self
    center.setNotificationCategories(Notice.categories)
    IslandKeeper.shared.start()
    // La montre réveille l'app sans fenêtre : l'écoute commence ici.
    WatchDesk.shared.start()
    application.registerForRemoteNotifications()
    return true
  }

  func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken token: Data) {
    IslandKeeper.shared.received(alertToken: token)
  }

  /// Une demande réglée ailleurs : sa notification n'a plus lieu d'être.
  func application(_ application: UIApplication, didReceiveRemoteNotification info: [AnyHashable: Any]) async -> UIBackgroundFetchResult {
    guard let settled = info["settled"] as? [String], !settled.isEmpty else { return .noData }
    let center = UNUserNotificationCenter.current()
    let gone = await center.deliveredNotifications()
      .filter { ($0.request.content.userInfo["request"] as? String).map(settled.contains) == true }
      .map(\.request.identifier)
    center.removeDeliveredNotifications(withIdentifiers: gone)
    return gone.isEmpty ? .noData : .newData
  }

  func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification) async -> UNNotificationPresentationOptions {
    let info = notification.request.content.userInfo
    // L'app ouverte sur ce serveur montre déjà la demande : pas de bandeau par-dessus.
    // Un envoi manqué se dit toujours.
    let shown = info["failed"] == nil && AppModel.shared.store?.server.id == info["link"] as? String && UIApplication.shared.applicationState == .active
    return shown ? [] : [.banner, .sound, .list]
  }

  func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse) async {
    let info = response.notification.request.content.userInfo
    let text = (response as? UNTextInputNotificationResponse)?.userText
    if let message = Notice.message(response.actionIdentifier, text: text, info: info) {
      await Resume.send(message.text, to: message.session, of: message.link, name: message.name)
    } else if info[DailyReminder.info] != nil {
      AppModel.shared.showToday()
    } else if let answer = Notice.reply(to: response.actionIdentifier, text: text, info: info) {
      let data = (try? JSONEncoder().encode(answer.reply)) ?? Data()
      await Answer.send(link: answer.link, session: answer.session, request: answer.request, reply: String(decoding: data, as: UTF8.self), label: answer.label, allows: response.actionIdentifier == Notice.allow)
    } else if let link = info["link"] as? String {
      AppModel.shared.go(to: (info["session"] as? String).map { .session(server: link, id: $0) } ?? .server(link))
    }
  }

  static func askPermission() async -> Bool {
    let granted = (try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound, .badge, .providesAppNotificationSettings])) ?? false
    if granted { UIApplication.shared.registerForRemoteNotifications() }
    return granted
  }
}
