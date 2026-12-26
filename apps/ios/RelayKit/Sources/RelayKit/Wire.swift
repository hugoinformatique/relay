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
public struct RelayAPI: Sendable {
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
  public func rename(_ id: String, to name: String) async throws -> Session {
    try Self.decode(from: await call("PATCH", "/v1/sessions/\(id)", RenameSession(name: name)))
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
  public func say(_ id: String, _ text: String, images: [String] = []) async throws {
    _ = try await call("POST", "/v1/sessions/\(id)/chat/messages", SendMessage(images: images, text: text), timeout: 30)
  }
  /// Demandes à la suite. Un agent plus ancien répond `route_not_found`.
  public func queue(_ id: String) async throws -> Queue { try await get("/v1/sessions/\(id)/queue") }
  public func enqueue(_ id: String, _ message: AddToQueue) async throws -> Queue { try Self.decode(from: await call("POST", "/v1/sessions/\(id)/queue", message)) }
  public func unqueue(_ id: String, _ item: String) async throws -> Queue { try Self.decode(from: await call("DELETE", "/v1/sessions/\(id)/queue/\(Self.segment(item))")) }
  public func pauseQueue(_ id: String, _ paused: Bool) async throws -> Queue { try Self.decode(from: await call("PUT", "/v1/sessions/\(id)/queue", SetQueue(paused: paused))) }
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
  public func changes(_ project: String, in folder: String? = nil) async throws -> Changes {
    try await get("/v1/projects/\(Self.segment(project))/changes", folder.map { ["folder": $0] } ?? [:], timeout: 40)
  }
  /// Les contrôles du projet passent avant la réponse : elle peut prendre plusieurs minutes.
  public func commit(_ project: String, in folder: String? = nil, _ changes: CommitChanges) async throws -> GitCommit {
    let request = WireRequest("POST", "/v1/projects/\(Self.segment(project))/commit", query: folder.map { ["folder": $0] } ?? [:], body: try Self.encoder.encode(changes), timeout: 330)
    return try Self.decode(from: await wire.send(request))
  }
  public func branches(_ id: String) async throws -> [Branch] { try await get("/v1/projects/\(Self.segment(id))/branches") }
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
  public func tools() async throws -> [Tool] { try await get("/v1/tools") }
  public func assistants() async throws -> [Assistant] { try await get("/v1/assistants") }
  public func update(tool: ToolId) async throws -> Job {
    try Self.decode(from: await call("POST", "/v1/tools/\(tool.rawValue)/update"))
  }

  // MARK: Envois vers l'iPhone

  public func push() async throws -> PushStatus { try await get("/v1/push") }
  public func setPushKey(_ key: PushKey) async throws { _ = try await call("PUT", "/v1/push/key", key) }
  public func removePushKey() async throws { _ = try await call("DELETE", "/v1/push/key") }
  public func register(_ device: PushDevice) async throws { _ = try await call("PUT", "/v1/push/device", device) }
  public func unregister() async throws { _ = try await call("DELETE", "/v1/push/device") }
  public func showing(_ activity: PushActivity) async throws { _ = try await call("PUT", "/v1/push/activity", activity) }
  public func testPush() async throws -> PushOutcome { try Self.decode(from: await call("POST", "/v1/push/test", timeout: 30)) }
}
