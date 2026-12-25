import ActivityKit
import AppIntents
import Foundation
import RelayKit
import WidgetKit

/// Répond à un agent depuis la Dynamic Island, l'écran verrouillé ou un widget, sans ouvrir l'app.
struct AnswerIntent: LiveActivityIntent {
  static let title: LocalizedStringResource = "Répondre à un agent"
  static let isDiscoverable = false
  /// Téléphone verrouillé : Face ID d'abord. Autoriser une commande n'est jamais anodin.
  static var authenticationPolicy: IntentAuthenticationPolicy { .requiresAuthentication }

  @Parameter(title: "Serveur") var link: String
  @Parameter(title: "Session") var session: String
  @Parameter(title: "Demande") var request: String
  @Parameter(title: "Réponse") var reply: String
  @Parameter(title: "Libellé") var label: String
  @Parameter(title: "Autorise") var allows: Bool

  init() {}

  init(link: String, ask: LiveAsk, reply: QuickReply) {
    self.link = link
    session = ask.session
    request = ask.request
    label = reply.label
    allows = ask.content.isApproval && reply.allows
    self.reply = (try? JSONEncoder().encode(reply.reply)).map { String(decoding: $0, as: UTF8.self) } ?? ""
  }

  func perform() async throws -> some IntentResult {
    await Answer.send(link: link, session: session, request: request, reply: reply, label: label, allows: allows)
    return .result()
  }
}

/// L'envoi d'une réponse hors de l'app : l'île montre l'envoi, puis le nouvel état du serveur.
nonisolated enum Answer {
  static func send(link: String, session: String, request: String, reply: String, label: String, allows: Bool) async {
    // Un bouton dessiné avant le réglage peut rester à l'écran : la règle se vérifie aussi au départ.
    guard !(allows && Choice.asksFace) else { return await Island.note(.failed("Ouvrez Relay pour autoriser"), link) }
    guard let api = Access.api(link), let reply = try? RelayAPI.decode(ChatReply.self, from: Data(reply.utf8)) else { return }
    await Island.note(.sending(label), link)
    do {
      try await api.reply(session, request: request, reply)
      await refresh(link, api)
    } catch let failure as Failure where failure.code == "request_closed" {
      // Déjà réglée ailleurs : l'état à jour suffit à le dire.
      await refresh(link, api)
    } catch {
      await Island.note(.failed((error as? Failure)?.what ?? "La réponse n’est pas partie"), link)
    }
    WidgetCenter.shared.reloadAllTimelines()
  }

  static func refresh(_ link: String, _ api: RelayAPI) async {
    // L'agent retire la demande tout de suite, mais l'outil met un instant à reprendre.
    try? await Task.sleep(for: .milliseconds(350))
    if let live = try? await api.live() { await Island.update(live, link) } else { await Island.note(nil, link) }
  }
}
