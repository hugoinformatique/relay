import MerjaKit
import UIKit
import UserNotifications
import WidgetKit

/// Ce que seul un délégué reçoit : le jeton des notifications, leurs boutons et les réveils silencieux.
final class AppDelegate: NSObject, UIApplicationDelegate, UNUserNotificationCenterDelegate {
  func application(_ application: UIApplication, didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
    #if DEBUG && targetEnvironment(simulator)
    Stall.watch()
    #endif
    if Tongue.note(in: Vault.shared) { WidgetCenter.shared.reloadAllTimelines() }
    let center = UNUserNotificationCenter.current()
    center.delegate = self
    center.setNotificationCategories(Notice.categories)
    Vault.keepSealCopies()
    NotifyModeIntent.apply = { await IslandKeeper.shared.apply($0) }
    IslandKeeper.shared.offerShortcuts()
    IslandKeeper.shared.start()
    // La montre réveille l'app sans fenêtre : l'écoute commence ici.
    WatchDesk.shared.start()
    application.registerForRemoteNotifications()
    return true
  }

  /// L'appui long sur l'icône est reçu par la scène. CarPlay garde la configuration d'Info.plist.
  func application(_ application: UIApplication, configurationForConnecting session: UISceneSession, options: UIScene.ConnectionOptions) -> UISceneConfiguration {
    guard session.role == .windowApplication else { return session.configuration }
    let configuration = UISceneConfiguration(name: session.configuration.name, sessionRole: session.role)
    configuration.delegateClass = QuickActions.self
    return configuration
  }

  func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken token: Data) {
    IslandKeeper.shared.received(alertToken: token)
  }

  /// Réveil silencieux : une demande réglée ailleurs retire sa notification ; en mode « App ouverte », une
  /// nouvelle s'écrit ici.
  func application(_ application: UIApplication, didReceiveRemoteNotification info: [AnyHashable: Any]) async -> UIBackgroundFetchResult {
    let settled = info["settled"] as? [String] ?? []
    var changed = false
    if !settled.isEmpty { changed = await Self.withdraw { ($0["request"] as? String).map(settled.contains) == true } }
    if let wake = Wake(info), NotifyMode.current == .running {
      await write(wake)
      changed = true
    }
    return changed ? .newData : .noData
  }

  private func write(_ wake: Wake) async {
    guard case .success(let sent) = Vault.open(wake.link, wake.sealed) else { return }
    // Répondre au réveil montre au serveur que l'app est là, et donne l'état du moment.
    let fresh = try? await Access.api(wake.link)?.live()
    let live = fresh ?? sent
    await IslandKeeper.shared.woke(live, wake.link)
    // En mode « App ouverte », le serveur n'annonce pas toujours ce qui s'est réglé ailleurs.
    if live.waiting == 0 { _ = await Self.withdraw { $0["link"] as? String == wake.link && $0["request"] != nil } }
    var about: String?
    if let sealed = wake.about, let seal = Vault.seal(wake.link), let data: Data = try? seal.open(sealed) { about = String(decoding: data, as: UTF8.self) }
    let watching = UIApplication.shared.applicationState == .active ? AppModel.shared.store?.server.id : nil
    // Le texte dit ce que l'envoi annonçait, pas l'état relu depuis.
    guard let writing = wake.writing(sent, about: about, mode: NotifyMode.current, watching: watching, guarded: Choice.asksFace) else { return }
    if writing.text.request != nil, live.waiting == 0 { return }
    let content = UNMutableNotificationContent()
    Notice.write(writing.text, into: content, link: wake.link)
    content.sound = writing.sound ? SoundMoment(note: wake.note).flatMap { SoundSettings.current.notification($0) } : nil
    try? await UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: writing.id, content: content, trigger: nil))
  }

  /// Retire les notifications affichées dont les données conviennent.
  private static func withdraw(_ matches: ([AnyHashable: Any]) -> Bool) async -> Bool {
    let center = UNUserNotificationCenter.current()
    let gone = await center.deliveredNotifications().filter { matches($0.request.content.userInfo) }.map(\.request.identifier)
    center.removeDeliveredNotifications(withIdentifiers: gone)
    return !gone.isEmpty
  }

  func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification) async -> UNNotificationPresentationOptions {
    let info = notification.request.content.userInfo
    // L'app ouverte sur ce serveur montre déjà la demande et la fait entendre : ni bandeau ni second son.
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

/// Les raccourcis de l'icône, app fermée ou déjà ouverte.
final class QuickActions: NSObject, UIWindowSceneDelegate {
  func scene(_ scene: UIScene, willConnectTo session: UISceneSession, options connectionOptions: UIScene.ConnectionOptions) {
    if let item = connectionOptions.shortcutItem { Self.run(item.type) }
  }

  func windowScene(_ windowScene: UIWindowScene, performActionFor shortcutItem: UIApplicationShortcutItem) async -> Bool {
    Self.run(shortcutItem.type)
  }

  @discardableResult private static func run(_ type: String) -> Bool {
    guard type.hasPrefix("notify."), let mode = NotifyMode(rawValue: String(type.dropFirst("notify.".count))) else { return false }
    AppModel.shared.confirmation = tr("Notifications : \(mode.label)")
    Task { await IslandKeeper.shared.apply(mode) }
    return true
  }
}
