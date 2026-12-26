import RelayKit
import UserNotifications

/// « Continuer » sur la notification d'un agent qui a fini : le message part sans ouvrir l'app.
enum Resume {
  static func send(_ text: String, to session: String, of link: String, name: String) async {
    let api = Access.api(link)
    let parcel = WristParcel(server: link, session: session, action: .say(text), label: text)
    let outcome = await WatchDesk.shared.courier.deliver(parcel, through: api, guarded: Choice.asksFace)
    if outcome.delivered {
      if let api { await Answer.refresh(link, api) }
      return
    }
    keep(text, session, link)
    await tell(outcome, text, session, link, name)
  }

  /// Le texte attend dans le champ de la conversation, à la suite de ce qui y était.
  private static func keep(_ text: String, _ session: String, _ link: String) {
    if let store = AppModel.shared.store, store.server.id == link {
      let conversation = store.conversation(session)
      conversation.draft = [conversation.draft, text].filter { !$0.isEmpty }.joined(separator: "\n")
    } else {
      let key = "draft.\(session)"
      Vault.shared.set([Vault.shared.string(forKey: key), text].compactMap(\.self).joined(separator: "\n"), forKey: key)
    }
  }

  private static func tell(_ outcome: WristOutcome, _ text: String, _ session: String, _ link: String, _ name: String) async {
    let content = UNMutableNotificationContent()
    let unsure = outcome == .uncertain
    content.title = unsure ? "Envoi incertain" : "Message non envoyé"
    content.subtitle = name
    content.body = "« \(text) »\n\(unsure ? "Vérifiez la conversation avant de renvoyer" : outcome.words). Le texte est gardé dans Relay."
    content.sound = .default
    content.threadIdentifier = link
    content.userInfo = ["link": link, "session": session, "name": name, "failed": true]
    // Après un envoi incertain, rien ne se renvoie d'un geste.
    content.categoryIdentifier = (unsure ? Notice.Category.open : Notice.Category.done).rawValue
    try? await UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: UUID().uuidString, content: content, trigger: nil))
  }
}
