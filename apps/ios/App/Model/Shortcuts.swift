import AppIntents
import RelayKit

/// Une session, telle que Siri et Raccourcis la connaissent.
struct SessionEntity: AppEntity {
  static let typeDisplayRepresentation = TypeDisplayRepresentation(name: "Session")
  static let defaultQuery = SessionQuery()

  var id: String
  var name: String
  var folder: String
  var mood: String

  var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(name)", subtitle: "\(folder), \(mood)") }

  init(_ line: LiveLine) { (id, name, folder, mood) = (line.session, line.name, line.folder ?? "", line.mood.words) }
}

struct SessionQuery: EntityStringQuery {
  func entities(for ids: [String]) async throws -> [SessionEntity] { (Snapshot.live?.lines ?? []).filter { ids.contains($0.session) }.map(SessionEntity.init) }
  func entities(matching text: String) async throws -> [SessionEntity] { (Snapshot.live?.lines ?? []).filter { $0.name.localizedStandardContains(text) }.map(SessionEntity.init) }
  func suggestedEntities() async throws -> [SessionEntity] { (Snapshot.live?.lines ?? []).map(SessionEntity.init) }
}

/// « Que font mes agents ? » : une phrase, sans ouvrir l'app.
struct AgentsStatusIntent: AppIntent {
  static let title: LocalizedStringResource = "État des agents"
  static let description = IntentDescription("Dit ce que font vos agents en ce moment.")
  static let authenticationPolicy = IntentAuthenticationPolicy.requiresAuthentication

  func perform() async throws -> some IntentResult & ProvidesDialog & ReturnsValue<String> {
    guard let id = Vault.shared.string(forKey: Choice.current), let api = Access.api(id) else { return .result(value: "", dialog: "Aucun serveur n’est relié à Relay.") }
    guard let live = try? await api.live() else { return .result(value: "", dialog: "Le serveur ne répond pas. Vérifiez Tailscale.") }
    Snapshot.live = live
    var words = "\(live.headline)."
    if let ask = live.ask { words += " \(ask.content.title)." }
    return .result(value: words, dialog: "\(words)")
  }
}

struct OpenSessionIntent: OpenIntent {
  static let title: LocalizedStringResource = "Ouvrir une session"

  @Parameter(title: "Session") var target: SessionEntity

  func perform() async throws -> some IntentResult {
    if let server = Vault.shared.string(forKey: Choice.current) { await MainActor.run { AppModel.shared.go(to: .session(server: server, id: target.id)) } }
    return .result()
  }
}

struct RelayShortcuts: AppShortcutsProvider {
  static var appShortcuts: [AppShortcut] {
    AppShortcut(intent: AgentsStatusIntent(), phrases: ["Que font mes agents dans \(.applicationName)", "État de \(.applicationName)"], shortTitle: "État des agents", systemImageName: "drop")
    AppShortcut(intent: StartSessionIntent(), phrases: ["Nouvelle session \(.applicationName)", "Lancer un agent avec \(.applicationName)"], shortTitle: "Nouvelle session", systemImageName: "plus")
    AppShortcut(intent: OpenSessionIntent(), phrases: ["Ouvrir \(\.$target) dans \(.applicationName)"], shortTitle: "Ouvrir une session", systemImageName: "bubble.left")
  }
}
