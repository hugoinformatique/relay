import RelayKit
import UserNotifications

/// Remplace le texte générique vu par Apple par le vrai, déchiffré ici, sur l'iPhone.
final class NotificationService: UNNotificationServiceExtension {
  private var finish: ((UNNotificationContent) -> Void)?
  private var content: UNMutableNotificationContent?

  override func didReceive(_ request: UNNotificationRequest, withContentHandler contentHandler: @escaping (UNNotificationContent) -> Void) {
    finish = contentHandler
    let content = request.content.mutableCopy() as? UNMutableNotificationContent
    self.content = content
    if let content { Notice.fill(content) }
    contentHandler(content ?? request.content)
    finish = nil
  }

  override func serviceExtensionTimeWillExpire() {
    if let content { finish?(content) }
  }
}
