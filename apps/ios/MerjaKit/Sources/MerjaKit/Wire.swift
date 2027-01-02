import Foundation

public struct WireRequest: Sendable {
  public var method: String
  public var path: String
  public var query: [String: String]
  public var body: Data?
  public var type: String
  public var timeout: TimeInterval

  public init(_ method: String, _ path: String, query: [String: String] = [:], body: Data? = nil, type: String = "application/json", timeout: TimeInterval = 15) {
    (self.method, self.path, self.query, self.body, self.type, self.timeout) = (method, path, query, body, type, timeout)
  }

  /// Chemin et paramètres, encodés.
  public var target: String {
    var parts = URLComponents()
    parts.percentEncodedPath = path
    if !query.isEmpty {
      parts.queryItems = query.sorted { $0.key < $1.key }.map { URLQueryItem(name: $0.key, value: $0.value) }
      // `+` se lit comme une espace côté serveur.
      parts.percentEncodedQuery = parts.percentEncodedQuery?.replacingOccurrences(of: "+", with: "%2B")
    }
    return parts.string ?? path
  }
}

public enum WireMessage: Hashable, Sendable {
  case text(String)
  case data(Data)
}

public protocol WireSocket: Sendable {
  func receive() async throws -> WireMessage
  func send(_ message: WireMessage) async throws
  /// Revient quand le serveur a répondu : une connexion morte ne se signale pas toute seule.
  func ping() async throws
  func close()
}

/// Ce qui porte les requêtes : le vrai serveur, ou la démonstration.
public protocol Wire: Sendable {
  /// Rend le corps d'une réponse réussie, sinon lève une `Failure`.
  func send(_ request: WireRequest) async throws -> Data
  func open(_ request: WireRequest) async throws -> any WireSocket
}

/// L'API de l'agent, telle que l'app s'en sert.
public struct MerjaAPI: Sendable {
  public let wire: any Wire
  public init(_ wire: any Wire) { self.wire = wire }

  static let decoder = JSONDecoder()
  static let encoder = JSONEncoder()

  public static func decode<T: Decodable>(_ type: T.Type = T.self, from data: Data) throws -> T {
    do { return try decoder.decode(type, from: data) } catch {
      throw Failure("invalid_response", detail: String(describing: error))
    }
  }

  public static func segment(_ text: String) -> String {
    let safe = CharacterSet(charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~")
    return text.addingPercentEncoding(withAllowedCharacters: safe) ?? text
  }

  private func get<T: Decodable>(_ path: String, _ query: [String: String] = [:], timeout: TimeInterval = 15) async throws -> T {
    try Self.decode(from: await wire.send(WireRequest("GET", path, query: query, timeout: timeout)))
  }

  private func call(_ method: String, _ path: String, _ body: (any Encodable & Sendable)? = nil, timeout: TimeInterval = 15) async throws -> Data {
    let data = try body.map { try Self.encoder.encode($0) }
    return try await wire.send(WireRequest(method, path, body: data, timeout: timeout))
  }

  // MARK: Serveur

  public func health() async throws -> Health { try await get("/v1/health", timeout: 8) }
  public func live() async throws -> Live { try await get("/v1/live", timeout: 8) }
  public func devices() async throws -> [Device] { try await get("/v1/devices") }
  public func revoke(device: String) async throws { _ = try await call("DELETE", "/v1/devices/\(Self.segment(device))") }
  public func events() async throws -> any WireSocket { try await wire.open(WireRequest("GET", "/v1/events")) }

  public func claim(code: String, device: String) async throws -> DeviceCredentials {
    try Self.decode(from: await call("POST", "/v1/pairing/claim", ClaimPairing(code: code, deviceName: device)))
  }

  // MARK: Sessions

  public func sessions() async throws -> [Session] { try await get("/v1/sessions") }

  public func create(_ session: CreateSession) async throws -> Session {
    try Self.decode(from: await call("POST", "/v1/sessions", session, timeout: 30))
  }
  /// `nil` rend à la session son titre automatique (capacité `sessions.title`).
  public func rename(_ id: String, to name: String?) async throws -> Session {
    try Self.decode(from: await call("PATCH", "/v1/sessions/\(id)", Renaming(name: name)))
  }
  /// `RenameSession` omettrait un nom absent, que l'agent refuse : ici `null` s'écrit.
  private struct Renaming: Encodable, Sendable {
    var name: String?
    enum Key: String, CodingKey { case name }
    func encode(to encoder: any Encoder) throws {
      var box = encoder.container(keyedBy: Key.self)
      if let name { try box.encode(name, forKey: .name) } else { try box.encodeNil(forKey: .name) }
    }
  }
  /// Modèles et niveaux de réflexion d'une session à ouvrir (capacité `sessions.advice`).
  public func launchOptions(_ wanted: LaunchRequest) async throws -> LaunchOptions {
    try Self.decode(from: await call("POST", "/v1/launch-options", wanted, timeout: 30))
  }
  /// Capacité `sessions.effort`, comme `setEffort`.
  public func effort(_ id: String) async throws -> SessionEffort { try await get("/v1/sessions/\(id)/effort", timeout: 30) }
  public func setEffort(_ id: String, to level: String, asDefault: Bool) async throws {
    _ = try await call("POST", "/v1/sessions/\(id)/effort", SetEffort(asDefault: asDefault, level: level), timeout: 30)
  }
  public func close(_ id: String) async throws { _ = try await call("DELETE", "/v1/sessions/\(id)") }
  public func reopen(_ id: String) async throws -> Session {
    try Self.decode(from: await call("POST", "/v1/sessions/\(id)/reopen", timeout: 30))
  }
  public func move(_ id: String, to account: String) async throws -> Session {
    try Self.decode(from: await call("POST", "/v1/sessions/\(id)/account", SwitchAccount(accountId: account), timeout: 30))
  }
  public func terminal(_ id: String, columns: Int, rows: Int, epoch: String?, since: UInt64?) async throws -> any WireSocket {
    var query = ["cols": String(columns), "rows": String(rows)]
    if let epoch, let since { (query["epoch"], query["since"]) = (epoch, String(since)) }
    return try await wire.open(WireRequest("GET", "/v1/sessions/\(id)/stream", query: query))
  }

  // MARK: Conversation

  public func chat(_ id: String, after known: Chat? = nil) async throws -> Chat {
    try await get("/v1/sessions/\(id)/chat", known.map { ["epoch": $0.epoch, "since": String($0.revision)] } ?? [:])
  }
  public func chat(_ id: String, before order: Int) async throws -> Chat {
    try await get("/v1/sessions/\(id)/chat", ["before": String(order)])
  }
  public func chat(_ id: String, agent: String) async throws -> Chat {
    try await get("/v1/sessions/\(id)/chat/agents/\(Self.segment(agent))")
  }
  public func commands(_ id: String) async throws -> [ChatCommand] { try await get("/v1/sessions/\(id)/chat/commands") }
  /// Sans les marques qui isolent un nom dans une phrase arabe : l'agent reprendrait un chemin qui n'existe pas.
  public func say(_ id: String, _ text: String, images: [String] = [], files: [String] = []) async throws {
    _ = try await call("POST", "/v1/sessions/\(id)/chat/messages", SendMessage(files: files, images: images, text: text.bare), timeout: 30)
  }
  /// Dépose un fichier pour le prochain message (capacité `sessions.files`) : ses octets bruts, son nom à part.
  public func add(file: Data, named name: String, to id: String) async throws -> SavedFile {
    try Self.decode(from: await wire.send(WireRequest("POST", "/v1/sessions/\(id)/files", query: ["name": name], body: file, type: "application/octet-stream", timeout: 600)))
  }
  /// Demandes à la suite. Un agent plus ancien répond `route_not_found`.
  public func queue(_ id: String) async throws -> Queue { try await get("/v1/sessions/\(id)/queue") }
  public func enqueue(_ id: String, _ message: AddToQueue) async throws -> Queue { try Self.decode(from: await call("POST", "/v1/sessions/\(id)/queue", message)) }
  public func unqueue(_ id: String, _ item: String) async throws -> Queue { try Self.decode(from: await call("DELETE", "/v1/sessions/\(id)/queue/\(Self.segment(item))")) }
  public func pauseQueue(_ id: String, _ paused: Bool) async throws -> Queue { try Self.decode(from: await call("PUT", "/v1/sessions/\(id)/queue", SetQueue(paused: paused))) }
  public func waits(_ id: String) async throws -> Waits { try await get("/v1/sessions/\(id)/waits") }
  /// Une attente déjà finie n'est pas une erreur : la liste est relue.
  public func stopWaiting(_ id: String, _ wait: String) async throws -> Waits {
    do { return try Self.decode(from: await call("DELETE", "/v1/sessions/\(id)/waits/\(Self.segment(wait))")) }
    catch let failure as Failure where failure.code == "wait_not_found" { return try await waits(id) }
  }
  /// Capacité `sessions.proofs`, comme `runProofs`.
  public func proofs(_ id: String) async throws -> Proofs { try await get("/v1/sessions/\(id)/proofs") }
  /// La demande part dans la file de l'outil.
  public func runProofs(_ id: String) async throws -> Queue { try Self.decode(from: await call("POST", "/v1/sessions/\(id)/proofs/run")) }
  /// Capacité `sessions.recap`, comme les deux suivantes.
  public func recap(_ id: String) async throws -> Recap { try await get("/v1/sessions/\(id)/recap") }
  /// `nil` : l'agent écrit s'il le peut, Merja sinon.
  public func askRecap(_ id: String, source: RecapSource? = nil) async throws -> Recap {
    try Self.decode(from: await call("POST", "/v1/sessions/\(id)/recap", AskRecap(source: source), timeout: 30))
  }
  public func forgetRecap(_ id: String) async throws { _ = try await call("DELETE", "/v1/sessions/\(id)/recap") }
  /// Capacité `sessions.topic`, comme `decide`.
  public func topic(_ id: String) async throws -> TopicState { try await get("/v1/sessions/\(id)/topic") }
  public func decide(_ id: String, _ action: TopicAction) async throws -> TopicOutcome {
    try Self.decode(from: await call("POST", "/v1/sessions/\(id)/topic", DecideTopic(action: action), timeout: 60))
  }
  /// Dépose une image pour le prochain message. Elle attend sur le serveur.
  public func add(image: Data, to id: String) async throws -> SavedImage {
    try Self.decode(from: await wire.send(WireRequest("POST", "/v1/sessions/\(id)/images", body: image, type: "application/octet-stream", timeout: 60)))
  }
  /// Service de transcription choisi sur ce serveur. Un agent plus ancien répond `route_not_found`.
  public func voice() async throws -> VoiceStatus { try await get("/v1/voice") }
  /// Le service est essayé avant d'être gardé.
  public func set(voice: SetVoice) async throws -> VoiceStatus { try Self.decode(from: await call("PUT", "/v1/voice", voice, timeout: 60)) }
  public func removeVoice() async throws -> VoiceStatus { try Self.decode(from: await call("DELETE", "/v1/voice")) }
  /// Un enregistrement WAV, mono, 16 bits, 16 kHz.
  public func transcript(of audio: Data) async throws -> String {
    let data = try await wire.send(WireRequest("POST", "/v1/voice/transcript", body: audio, type: "application/octet-stream", timeout: 240))
    return try Self.decode(Transcript.self, from: data).text
  }
  public func interrupt(_ id: String) async throws { _ = try await call("POST", "/v1/sessions/\(id)/chat/interrupt") }
  public func reply(_ id: String, request: String, _ reply: ChatReply) async throws {
    _ = try await call("POST", "/v1/sessions/\(id)/chat/requests/\(Self.segment(request))", reply)
  }

  // MARK: Projets

  public func projects() async throws -> [Project] { try await get("/v1/projects") }
  public func project(_ id: String) async throws -> ProjectDetail { try await get("/v1/projects/\(Self.segment(id))") }
  public func removeCopy(_ project: String, _ path: String) async throws -> RemovedCopy {
    try Self.decode(from: await wire.send(WireRequest("DELETE", "/v1/projects/\(Self.segment(project))/copies", query: ["path": path], timeout: 60)))
  }
  /// Capacité `projects.worktrees`.
  public func worktrees(_ project: String) async throws -> Worktrees { try await get("/v1/projects/\(Self.segment(project))/worktrees", timeout: 30) }
  /// Capacité `projects.labels`. Le nom et la note sont remplacés ensemble : un champ absent s'efface.
  public func label(_ project: String, _ path: String, _ label: WorktreeLabel) async throws {
    let request = WireRequest("PUT", "/v1/projects/\(Self.segment(project))/worktrees/label", query: ["path": path], body: try Self.encoder.encode(label))
    _ = try await wire.send(request)
  }
  public func changes(_ project: String, in folder: String? = nil) async throws -> Changes {
    try await get("/v1/projects/\(Self.segment(project))/changes", folder.map { ["folder": $0] } ?? [:], timeout: 40)
  }
  /// Les contrôles du projet passent avant la réponse : elle peut prendre plusieurs minutes.
  public func commit(_ project: String, in folder: String? = nil, _ changes: CommitChanges) async throws -> GitCommit {
    let request = WireRequest("POST", "/v1/projects/\(Self.segment(project))/commit", query: folder.map { ["folder": $0] } ?? [:], body: try Self.encoder.encode(changes), timeout: 330)
    return try Self.decode(from: await wire.send(request))
  }
  public func branches(_ id: String) async throws -> [Branch] { try await get("/v1/projects/\(Self.segment(id))/branches") }
  /// Capacité `projects.weight`, comme les deux suivantes.
  public func weight(_ project: String, _ of: Weighed) async throws -> Weight {
    try await get("/v1/projects/\(Self.segment(project))/weight", of.query)
  }
  /// Lance la mesure. Elle se lit ensuite, tant que l'état est `measuring`.
  public func measure(_ project: String, _ of: Weighed) async throws -> Weight {
    try Self.decode(from: await wire.send(WireRequest("POST", "/v1/projects/\(Self.segment(project))/weight", query: of.query)))
  }
  public func cut(_ project: String, _ cuts: SetCuts) async throws -> Weight {
    try Self.decode(from: await call("PUT", "/v1/projects/\(Self.segment(project))/cuts", cuts))
  }
  public func graph(_ id: String, limit: Int = 60) async throws -> Graph {
    try await get("/v1/projects/\(Self.segment(id))/graph", ["limit": String(limit)])
  }

  // MARK: Apps en développement

  public func sites() async throws -> [Site] { try await get("/v1/ports") }
  /// Une connexion vers l'app de ce port : ses octets, dans les deux sens.
  public func reach(_ port: Int) async throws -> any WireSocket { try await wire.open(WireRequest("GET", "/v1/ports/\(port)/stream")) }

  // MARK: Pull requests

  public func pulls(fresh: Bool = false) async throws -> Pulls {
    try await get("/v1/pulls", fresh ? ["fresh": "true"] : [:], timeout: 40)
  }
  public func pull(_ project: String, _ number: Int) async throws -> PullDetail {
    try await get("/v1/projects/\(Self.segment(project))/pulls/\(number)", timeout: 40)
  }
  public func review(_ project: String, _ number: Int, _ review: ReviewPull) async throws {
    _ = try await call("POST", "/v1/projects/\(Self.segment(project))/pulls/\(number)/reviews", review, timeout: 40)
  }
  public func merge(_ project: String, _ number: Int, _ merge: MergePull) async throws -> Merged {
    try Self.decode(from: await call("POST", "/v1/projects/\(Self.segment(project))/pulls/\(number)/merge", merge, timeout: 40))
  }

  // MARK: Tâches programmées

  public func routines() async throws -> [Routine] { try await get("/v1/routines") }
  public func create(routine: RoutineSettings) async throws -> Routine { try Self.decode(from: await call("POST", "/v1/routines", routine)) }
  public func update(routine id: String, _ settings: RoutineSettings) async throws -> Routine {
    try Self.decode(from: await call("PUT", "/v1/routines/\(Self.segment(id))", settings))
  }
  public func remove(routine id: String) async throws { _ = try await call("DELETE", "/v1/routines/\(Self.segment(id))") }
  public func run(routine id: String) async throws -> Routine { try Self.decode(from: await call("POST", "/v1/routines/\(Self.segment(id))/run", timeout: 30)) }

  // MARK: Demandes enregistrées

  public func prompts() async throws -> [SavedPrompt] { try await get("/v1/prompts") }
  public func create(prompt: PromptSettings) async throws -> SavedPrompt { try Self.decode(from: await call("POST", "/v1/prompts", prompt)) }
  public func update(prompt id: String, _ settings: PromptSettings) async throws -> SavedPrompt {
    try Self.decode(from: await call("PUT", "/v1/prompts/\(Self.segment(id))", settings))
  }
  public func remove(prompt id: String) async throws { _ = try await call("DELETE", "/v1/prompts/\(Self.segment(id))") }

  // MARK: Retour en arrière

  public func points(_ session: String) async throws -> Points { try await get("/v1/sessions/\(session)/points", timeout: 30) }
  public func point(_ session: String, _ point: String) async throws -> PointDetail {
    try await get("/v1/sessions/\(session)/points/\(Self.segment(point))", timeout: 40)
  }
  public func restore(_ session: String, _ point: String) async throws -> Restored {
    try Self.decode(from: await call("POST", "/v1/sessions/\(session)/points/\(Self.segment(point))/restore", timeout: 120))
  }

  // MARK: Conversations passées

  public func search(_ words: String) async throws -> SearchResults { try await get("/v1/search", ["q": words]) }
  public func open(conversation: OpenConversation) async throws -> Session {
    try Self.decode(from: await call("POST", "/v1/conversations/open", conversation, timeout: 30))
  }
  public func digest(day: String, timezone: String) async throws -> DayDigest {
    try await get("/v1/digest", ["day": day, "timezone": timezone], timeout: 30)
  }

  // MARK: Tickets

  public func issues(fresh: Bool = false) async throws -> Issues { try await get("/v1/issues", fresh ? ["fresh": "true"] : [:], timeout: 40) }
  public func issue(_ project: String, _ number: Int) async throws -> IssueDetail {
    try await get("/v1/projects/\(Self.segment(project))/issues/\(number)", timeout: 40)
  }
  public func start(issue number: Int, in project: String, _ wanted: StartIssue) async throws -> Session {
    try Self.decode(from: await call("POST", "/v1/projects/\(Self.segment(project))/issues/\(number)/start", wanted, timeout: 60))
  }

  // MARK: Consommation et outils

  public func usage(days: Int = 30) async throws -> Usage { try await get("/v1/usage", ["days": String(days)]) }
  public func accounts() async throws -> Accounts { try await get("/v1/accounts") }
  public func add(account: AddAccount) async throws { _ = try await call("POST", "/v1/accounts", account, timeout: 30) }
  /// Un compte neuf, à connecter ensuite. L'agent rend la liste entière : le nouveau est celui que `known` n'a pas.
  public func create(account: AddAccount, besides known: [Account]) async throws -> Account? {
    let all = try Self.decode(Accounts.self, from: await call("POST", "/v1/accounts", account, timeout: 30)).accounts
    return all.first { one in !known.contains { $0.id == one.id } }
  }
  public func rename(account id: String, to label: String) async throws {
    _ = try await call("PATCH", "/v1/accounts/\(Self.segment(id))", RenameAccount(label: label))
  }
  /// Le dossier du compte et sa connexion restent sur le serveur.
  public func forget(account id: String) async throws { _ = try await call("DELETE", "/v1/accounts/\(Self.segment(id))") }
  /// Demande à chaque compte Claude ses limites : la réponse part aussitôt, un événement annonce les chiffres.
  public func askLimits() async throws { _ = try await call("POST", "/v1/usage/limits") }
  public func tools() async throws -> [Tool] { try await get("/v1/tools") }
  public func assistants() async throws -> [Assistant] { try await get("/v1/assistants") }

  // MARK: Outils et réglages du serveur

  /// `closing` : fermer les sessions qui se servent de l'outil, que l'agent rouvre ensuite.
  public func run(_ action: ToolAct, _ target: ToolTarget, closing: Bool = false) async throws -> Job {
    let query = closing ? ["close_sessions": "true"] : [:]
    return try Self.decode(from: await wire.send(WireRequest("POST", "\(target.path)/\(action.rawValue)", query: query, timeout: 30)))
  }
  public func job(_ id: String) async throws -> Job { try await get("/v1/jobs/\(Self.segment(id))") }
  public func autoUpdate() async throws -> Bool { try await (get("/v1/tools/auto-update") as AutoUpdate).enabled }
  public func set(autoUpdate: Bool) async throws { _ = try await call("PUT", "/v1/tools/auto-update", AutoUpdate(enabled: autoUpdate)) }
  /// Capacité `captures`.
  public func lightCaptures() async throws -> Bool { try await (get("/v1/tools/captures") as LightCaptures).enabled }
  public func set(lightCaptures: Bool) async throws { _ = try await call("PUT", "/v1/tools/captures", LightCaptures(enabled: lightCaptures)) }
  public func trustsFolders() async throws -> Bool { try await (get("/v1/folders/trust") as TrustFolders).enabled }
  public func set(trustsFolders: Bool) async throws { _ = try await call("PUT", "/v1/folders/trust", TrustFolders(enabled: trustsFolders)) }
  public func needs() async throws -> Needs { try await get("/v1/needs") }
  public func roots() async throws -> [String] { try await (get("/v1/roots") as Roots).roots }
  public func set(roots: [String]) async throws -> [String] { try Self.decode(Roots.self, from: await call("PUT", "/v1/roots", Roots(roots: roots))).roots }
  public func create(project: CreateProject) async throws -> CreatedProject { try Self.decode(from: await call("POST", "/v1/projects", project, timeout: 30)) }
  public func costly() async throws -> [Finding] { try await (get("/v1/advice") as Advice).findings }
  public func fix(_ finding: String) async throws { _ = try await call("POST", "/v1/advice/\(Self.segment(finding))/fix") }

  /// Un terminal du serveur, le temps d'une connexion ou d'une commande d'administrateur.
  public func signIn(_ door: SignIn) async throws -> Session {
    switch door {
    case .account(let id): try Self.decode(from: await call("POST", "/v1/accounts/\(Self.segment(id))/login", timeout: 30))
    case .github: try Self.decode(from: await call("POST", "/v1/github/login", timeout: 30))
    case .needs: try Self.decode(from: await call("POST", "/v1/needs/terminal", timeout: 30))
    case .mcp(let account, let name): try Self.decode(from: await call("POST", "/v1/config/mcp/login", McpLogin(accountId: account, name: name), timeout: 30))
    }
  }
  public func installGitHubTool() async throws -> Job { try Self.decode(from: await call("POST", "/v1/github/install", timeout: 30)) }
  public func screen(_ id: String) async throws -> ScreenText { try await get("/v1/sessions/\(id)/screen", timeout: 8) }

  // MARK: Skills, serveurs MCP et consignes

  public func library() async throws -> Library { try await get("/v1/library") }
  public func bank(_ source: String) async throws -> BankContent { try await get("/v1/library/bank", ["source": source], timeout: 60) }
  public func skill(_ source: String, commit: String, path: String) async throws -> SkillPreview {
    try await get("/v1/library/skill", ["source": source, "commit": commit, "path": path], timeout: 60)
  }
  public func install(_ skill: InstallSkill) async throws { _ = try await call("POST", "/v1/library/install", skill, timeout: 60) }
  /// `force` : la retirer même si elle a été modifiée sur le serveur.
  public func remove(skill id: String, force: Bool) async throws {
    _ = try await wire.send(WireRequest("DELETE", "/v1/library/installed/\(Self.segment(id))", query: force ? ["force": "true"] : [:]))
  }
  public func skills() async throws -> Skills { try await get("/v1/config/skills") }
  public func mcpServers() async throws -> McpServers { try await get("/v1/config/mcp") }
  public func mcpCheck(again: Bool = false) async throws -> McpCheck {
    again ? try Self.decode(from: await call("POST", "/v1/config/mcp/health")) : try await get("/v1/config/mcp/health")
  }
  public func instructions() async throws -> [InstructionFile] { try await (get("/v1/config/instructions") as Instructions).files }
  public func instructions(_ id: String) async throws -> InstructionContent { try await get("/v1/config/instructions/\(Self.segment(id))") }

  // MARK: Agent du serveur

  public func agentVersions() async throws -> AgentVersions { try await get("/v1/agent/versions") }
  /// La version publiée (capacité `agent.release`). L'agent la lit sur GitHub.
  public func agentRelease() async throws -> AgentRelease { try await get("/v1/agent/release", timeout: 25) }
  func agentUpdate() async throws -> UpdateStatus { try await get("/v1/agent/update", timeout: 8) }
  /// L'agent télécharge avant de répondre : la réponse peut tarder.
  func installRelease() async throws { _ = try await call("POST", "/v1/agent/release", timeout: 270) }
  func rollBackAgent() async throws { _ = try await call("POST", "/v1/agent/rollback", timeout: 30) }

  // MARK: Envois vers l'iPhone

  public func push() async throws -> PushStatus { try await get("/v1/push") }
  public func setPushKey(_ key: PushKey) async throws { _ = try await call("PUT", "/v1/push/key", key) }
  public func removePushKey() async throws { _ = try await call("DELETE", "/v1/push/key") }
  public func register(_ device: PushDevice) async throws { _ = try await call("PUT", "/v1/push/device", device) }
  public func unregister() async throws { _ = try await call("DELETE", "/v1/push/device") }
  public func showing(_ activity: PushActivity) async throws { _ = try await call("PUT", "/v1/push/activity", activity) }
  public func testPush() async throws -> PushOutcome { try Self.decode(from: await call("POST", "/v1/push/test", timeout: 30)) }
}
