import Foundation
import RelayKit
import UserNotifications

/// Les notifications de Relay : leur texte, leurs boutons, et de quoi y répondre.
nonisolated enum Notice {
  /// Les catégories sont déclarées une fois pour toutes : une notification peut arriver app fermée.
  enum Category: String, CaseIterable {
    case approval, plan, folder, question, done, open
  }

  static let allow = "allow"
  static let deny = "deny"
  static let answer = "answer"
  static let resume = "resume"

  static var categories: Set<UNNotificationCategory> {
    func button(_ id: String, _ title: String, _ options: UNNotificationActionOptions, _ symbol: String) -> UNNotificationAction {
      UNNotificationAction(identifier: id, title: title, options: options, icon: UNNotificationActionIcon(systemImageName: symbol))
    }
    func yesNo(_ category: Category, _ matter: Matter) -> UNNotificationCategory {
      UNNotificationCategory(identifier: category.rawValue, actions: [
        button(allow, ChoiceEffect.allowOnce.short(matter), .authenticationRequired, "checkmark"),
        button(deny, ChoiceEffect.deny.short(matter), [.authenticationRequired, .destructive], "xmark"),
      ], intentIdentifiers: [])
    }
    let write = UNTextInputNotificationAction(
      identifier: answer, title: "Répondre", options: .authenticationRequired,
      icon: UNNotificationActionIcon(systemImageName: "arrow.up"), textInputButtonTitle: "Envoyer", textInputPlaceholder: "Votre réponse")
    // La suite se dicte depuis la notification, au poignet comme sur l'iPhone.
    let goOn = UNTextInputNotificationAction(
      identifier: resume, title: "Continuer", options: .authenticationRequired,
      icon: UNNotificationActionIcon(systemImageName: "mic.fill"), textInputButtonTitle: "Envoyer", textInputPlaceholder: "Votre message")
    return [
      UNNotificationCategory(identifier: Category.done.rawValue, actions: [goOn], intentIdentifiers: []),
      yesNo(.approval, .action), yesNo(.plan, .plan), yesNo(.folder, .folder),
      UNNotificationCategory(identifier: Category.question.rawValue, actions: [write], intentIdentifiers: []),
      UNNotificationCategory(identifier: Category.open.rawValue, actions: [], intentIdentifiers: []),
    ]
  }

  static func category(_ ask: LiveAsk) -> Category {
    if ask.content.isPartial || (ask.content.isApproval && Choice.asksFace) { return .open }
    return switch ask.content {
    case .approval: .approval
    case .plan: .plan
    case .folder: .folder
    case .question: .question
    case .unknown: .open
    }
  }

  /// Remplit une notification reçue. Rien ne change si le contenu ne s'ouvre pas : le texte générique reste vrai.
  static func fill(_ content: UNMutableNotificationContent) {
    let info = content.userInfo
    guard let link = info["link"] as? String, let sealed = info["sealed"] as? String,
      let seal = Vault.seal(link), let live: Live = try? seal.open(sealed)
    else { return }
    let about = (info["about"] as? String).flatMap { try? seal.open($0) as Data }.map { String(decoding: $0, as: UTF8.self) }
    compose(content, note: info["note"] as? String ?? "", about: about, live: live, link: link)
  }

  static func compose(_ content: UNMutableNotificationContent, note: String, about: String?, live: Live, link: String) {
    var info = content.userInfo
    info["link"] = link
    content.threadIdentifier = link
    switch note {
    case "ask":
      guard let ask = live.ask, let line = live.leading else { return }
      content.title = line.name
      content.subtitle = ask.content.title
      content.body = ask.content.subject ?? (ask.others > 0 ? "Et \(Format.plural(ask.others, "autre demande", "autres demandes"))" : "Ouvrez Relay pour répondre")
      if case .question(let question) = ask.content, !question.options.isEmpty { content.body = question.options.joined(separator: "\n") }
      content.categoryIdentifier = category(ask).rawValue
      content.interruptionLevel = .timeSensitive
      info["session"] = ask.session
      info["request"] = ask.request
      if let data = try? JSONEncoder().encode(ask) { info["ask"] = data }
    case "done", "limit":
      guard let about else { return }
      // Deux sessions peuvent porter le même nom : celle qui vient de finir est la bonne.
      let line = live.lines.first { $0.name == about && $0.mood == .done } ?? live.lines.first { $0.name == about }
      content.title = about
      if note == "limit" { content.body = "La limite du compte est atteinte. Changez de compte pour continuer." } else {
        content.body = line?.workedMs.map { "Terminé en \(Format.lasting(ms: $0))" } ?? "Terminé"
      }
      // Sans la session, il n'y a personne à qui écrire.
      if let line {
        info["session"] = line.session
        info["name"] = about
      }
      content.categoryIdentifier = (note == "done" && line != nil ? Category.done : Category.open).rawValue
    default: return
    }
    content.userInfo = info
  }

  /// Le message écrit sous « Continuer ». Vide, il ne part pas.
  static func message(_ action: String, text: String?, info: [AnyHashable: Any]) -> (link: String, session: String, name: String, text: String)? {
    guard action == resume, let link = info["link"] as? String, let session = info["session"] as? String,
      let text = text?.trimmingCharacters(in: .whitespacesAndNewlines), !text.isEmpty
    else { return nil }
    return (link, session, info["name"] as? String ?? "", text)
  }

  /// La réponse qui correspond au bouton choisi.
  static func reply(to action: String, text: String?, info: [AnyHashable: Any]) -> (link: String, session: String, request: String, reply: ChatReply, label: String)? {
    guard let link = info["link"] as? String, let data = info["ask"] as? Data, let ask = try? JSONDecoder().decode(LiveAsk.self, from: data) else { return nil }
    let reply: (ChatReply, String)?
    switch (action, ask.content) {
    case (allow, let content): reply = content.choices.approval.map { (.choice(.init(id: $0.id)), $0.effect.short(content.matter)) }
    case (deny, let content): reply = content.choices.refusal.map { (.choice(.init(id: $0.id)), $0.effect.short(content.matter)) }
    case (answer, .question(let question)):
      reply = text.map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }.flatMap { $0.isEmpty ? nil : (.answers(.init(answers: [question.id: [$0]])), $0) }
    default: reply = nil
    }
    return reply.map { (link, ask.session, ask.request, $0.0, $0.1) }
  }
}
