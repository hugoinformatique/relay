import Network
import RelayKit
import SwiftUI
import WidgetKit

/// Une demande et la session qui la pose.
struct Ask: Identifiable, Hashable {
  var session: Session
  var request: ChatRequest
  var id: String { request.id }
}

/// Un serveur suivi en direct. L'agent annonce ce qui change, l'app relit seulement cela.
@Observable final class ServerStore {
  enum Link: Equatable {
    case connecting
    case online
    case offline(Failure)
  }

  enum Part: Hashable { case sessions, live, health, projects, pulls, usage, accounts, tools, assistants, devices, push, routines, prompts, issues }

  let server: Server
  @ObservationIgnored let api: RelayAPI

  private(set) var link = Link.connecting
  private(set) var sessions: [Session]?
  private(set) var live: Live?
  private(set) var health: Health?
  private(set) var projects: [Project]?
  private(set) var pulls: Pulls?
  private(set) var usage: Usage?
  private(set) var accounts: Accounts?
  private(set) var tools: [Tool]?
  private(set) var assistants: [Assistant]?
  private(set) var devices: [Device]?
  private(set) var push: PushStatus?
  private(set) var routines: [Routine]?
  private(set) var prompts: [SavedPrompt]?
  private(set) var issues: Issues?
  /// Apps en développement que cet iPhone peut ouvrir.
  private(set) var sites: [Site] = []
  private(set) var jobs: [String: Job] = [:]
  private(set) var failures: [Part: Failure] = [:]
  private(set) var asks: [Ask] = []

  private var conversations: [String: Conversation] = [:]
  @ObservationIgnored private var running: Task<Void, Never>?
  @ObservationIgnored private var reading: Set<Part> = []
  @ObservationIgnored private var again: Set<Part> = []
  @ObservationIgnored private var wake: CheckedContinuation<Void, Never>?
  @ObservationIgnored private var drawnAt = Date.distantPast
  @ObservationIgnored private var drawn = ""

  init(_ server: Server) {
    self.server = server
    api = Access.api(server) ?? RelayAPI(NoWire())
    if server.isDemo { Vault.forgetDemo() }
  }

  // MARK: Connexion

  func start() {
    guard running == nil else { return }
    running = Task { [weak self] in await self?.follow() }
  }

  func stop() {
    running?.cancel()
    running = nil
    resume()
  }

  /// Le réseau revient, ou l'utilisateur insiste : on n'attend pas la prochaine tentative.
  func resume() {
    wake?.resume()
    wake = nil
  }

  private func follow() async {
    let network = NWPathMonitor()
    network.pathUpdateHandler = { path in
      if path.status == .satisfied { Task { @MainActor [weak self] in self?.resume() } }
    }
    network.start(queue: .main)
    defer { network.cancel() }
    var delay = 1.0
    while !Task.isCancelled {
      do {
        try await listen { delay = 1 }
      } catch {
        if Task.isCancelled { return }
        let failure = error as? Failure ?? .offline
        withAnimation { link = .offline(failure) }
        if failure.isFinal { return }
      }
      await rest(delay)
      delay = min(delay * 2, 15)
    }
  }

  private func rest(_ seconds: Double) async {
    let timer = Task { [weak self] in
      try await Task.sleep(for: .seconds(seconds))
      self?.resume()
    }
    await withCheckedContinuation { wake = $0 }
    timer.cancel()
  }

  private func listen(ready: () -> Void) async throws {
    let socket = try await api.events()
    defer { socket.close() }
    // Une première lecture franche : tant qu'elle échoue, on n'est pas relié.
    let (sessions, live) = try await (api.sessions(), api.live())
    adopt(sessions)
    adopt(live)
    ready()
    withAnimation { link = .online }
    for part in [Part.health, .projects, .pulls, .usage, .accounts, .tools, .assistants, .devices, .push, .routines, .prompts, .issues] where isLoaded(part) || part == .health || part == .accounts || part == .usage {
      Task { await read(part) }
    }
    for conversation in conversations.values where conversation.isWatched { Task { await conversation.read() } }

    let pulse = Task {
      while true {
        try await Task.sleep(for: .seconds(20))
        let limit = Task {
          try await Task.sleep(for: .seconds(8))
          socket.close()
        }
        do { try await socket.ping() } catch { socket.close() }
        limit.cancel()
      }
    }
    defer { pulse.cancel() }
    try await withTaskCancellationHandler {
      while true {
        guard case .text(let text) = try await socket.receive() else { continue }
        if let event: ServerEvent = try? RelayAPI.decode(from: Data(text.utf8)) { handle(event) }
      }
    } onCancel: { socket.close() }
  }

  private func handle(_ event: ServerEvent) {
    switch event {
    case .resync:
      for part in [Part.sessions, .live, .projects, .pulls, .usage, .accounts, .tools, .devices, .routines, .prompts, .issues] where isLoaded(part) { Task { await read(part) } }
      for conversation in conversations.values where conversation.isWatched { Task { await conversation.read() } }
    case .job(let body):
      jobs[body.job.id] = body.job
      if body.job.state != .running { Task { await read(.tools) } }
    case .changed(let change):
      switch change.topic {
      case .sessions:
        Task { await read(.sessions) }
        Task { await read(.live) }
      case .chat:
        Task { await read(.live) }
        for (id, conversation) in conversations where conversation.isWatched && (change.id == nil || change.id == id) { Task { await conversation.read() } }
      case .projects: again(.projects)
      case .tools: again(.tools)
      case .accounts: again(.accounts)
      case .usage: again(.usage)
      case .devices: again(.devices)
      case .update: again(.health)
      case .routines: again(.routines)
      case .prompts: again(.prompts)
      case .mcp, .unknown: break
      }
    case .unknown: break
    }
  }

  private func again(_ part: Part) { if isLoaded(part) { Task { await read(part) } } }

  private func isLoaded(_ part: Part) -> Bool {
    switch part {
    case .sessions: sessions != nil
    case .live: live != nil
    case .health: health != nil
    case .projects: projects != nil
    case .pulls: pulls != nil
    case .usage: usage != nil
    case .accounts: accounts != nil
    case .tools: tools != nil
    case .assistants: assistants != nil
    case .devices: devices != nil
    case .push: push != nil
    case .routines: routines != nil
    case .prompts: prompts != nil
    case .issues: issues != nil
    }
  }

  // MARK: Lecture

  /// Une lecture à la fois par sujet. Les demandes arrivées entre-temps n'en déclenchent qu'une autre.
  func read(_ part: Part) async {
    guard !reading.contains(part) else {
      again.insert(part)
      return
    }
    reading.insert(part)
    defer { reading.remove(part) }
    repeat {
      again.remove(part)
      do {
        try await fetch(part)
        failures[part] = nil
      } catch is CancellationError {
        return
      } catch {
        failures[part] = error as? Failure ?? .offline
      }
      // Une réponse en train de s'écrire annonce dix changements par seconde.
      if part == .live, again.contains(part) { try? await Task.sleep(for: .milliseconds(600)) }
    } while again.contains(part)
  }

  private func fetch(_ part: Part) async throws {
    switch part {
    case .sessions: adopt(try await api.sessions())
    case .live: adopt(try await api.live())
    case .health: health = try await api.health()
    case .projects: projects = try await api.projects()
    case .pulls: pulls = try await api.pulls(fresh: pulls != nil)
    case .usage:
      usage = try await api.usage()
      remember()
    case .accounts:
      accounts = try await api.accounts()
      remember()
    case .tools: tools = try await api.tools()
    case .assistants: assistants = try await api.assistants()
    case .devices: devices = try await api.devices()
    case .push: push = try await api.push()
    case .routines: routines = try await api.routines()
    case .prompts: prompts = try await api.prompts()
    case .issues: issues = try await api.issues(fresh: issues != nil)
    }
  }

  private func adopt(_ new: [Session]) {
    withAnimation(.snappy) { sessions = new }
    let known = Set(new.map(\.id))
    conversations = conversations.filter { known.contains($0.key) || $0.value.isWatched }
    for session in new where session.waiting { Task { await conversation(session.id).read() } }
    gather()
  }

  private func adopt(_ new: Live) {
    withAnimation(.snappy) { live = new }
    Snapshot.live = new
    Task { await IslandKeeper.shared.show(new, server) }
    WatchDesk.shared.changed(new, server)
    // iOS compte les relectures de widgets : seulement quand l'essentiel change.
    let gist = "\(new.headline) \(new.leading?.name ?? "") \(new.ask?.request ?? "")"
    if gist != drawn, Date.now.timeIntervalSince(drawnAt) > 5 {
      (drawn, drawnAt) = (gist, .now)
      WidgetCenter.shared.reloadTimelines(ofKind: "agents")
    }
  }

  private func remember() {
    guard let accounts, let usage else { return }
    Snapshot.quotas = Quota.read(accounts, usage, advised: Set([ToolId.claude, .codex].compactMap { advice(for: $0)?.accountId }), nowMs: Format.ms(.now))
    WidgetCenter.shared.reloadTimelines(ofKind: "quota")
  }

  // MARK: Conversations et demandes

  func conversation(_ id: String) -> Conversation {
    if let known = conversations[id] { return known }
    let new = Conversation(id, api: api) { [weak self] in self?.gather() }
    conversations[id] = new
    return new
  }

  /// Les demandes de toutes les sessions, la plus ancienne d'abord.
  private func gather() {
    let new = (sessions ?? []).filter(\.waiting).flatMap { session in
      (conversations[session.id]?.chat?.requests ?? []).map { Ask(session: session, request: $0) }
    }.sorted { $0.request.atMs < $1.request.atMs }
    if new != asks { withAnimation(.snappy) { asks = new } }
  }

  func session(_ id: String) -> Session? { sessions?.first { $0.id == id } }
  func line(_ id: String) -> LiveLine? { live?.lines.first { $0.session == id } }

  func answer(_ ask: Ask, _ reply: ChatReply) async throws {
    try await conversation(ask.session.id).reply(ask.request.id, reply)
    await read(.sessions)
    await read(.live)
  }

  // MARK: Sessions

  func create(_ request: CreateSession, message: String) async throws -> Session {
    let session = try await api.create(request)
    await read(.sessions)
    if request.kind.talks, !message.isEmpty { conversation(session.id).open(with: message) }
    return session
  }

  func close(_ session: Session, withCopy: Bool = false) async throws {
    let project = self.project(of: session)
    try await api.close(session.id)
    withAnimation(.snappy) { sessions?.removeAll { $0.id == session.id } }
    // L'agent garde de lui-même une copie qui contient du travail non enregistré.
    if withCopy, let project { _ = try? await api.removeCopy(project.id, session.cwd) }
  }

  /// Projet d'une session : le plus profond de ceux qui la contiennent.
  func project(of session: Session) -> Project? {
    projects?.filter { session.belongs(to: $0.path) }.max { $0.path.count < $1.path.count }
  }

  func can(_ capability: String) -> Bool { health?.capabilities.contains(capability) == true }

  // MARK: Apps en développement

  /// Rien n'annonce qu'une app démarre ou s'arrête : tant qu'un écran les montre, on relit.
  func followSites() async {
    // Sans la liste des projets, une session ne se rattache à aucun.
    if projects == nil { Task { await read(.projects) } }
    while !Task.isCancelled {
      // Un agent plus ancien les liste, sans savoir les ouvrir d'ici.
      if can("ports.stream") {
        if let found = try? await api.sites(), found != sites { withAnimation(.snappy) { sites = found } }
      } else { sites = [] }
      try? await Task.sleep(for: .seconds(health == nil ? 1 : 8))
    }
  }

  /// Celles d'une session : les pages avant les API, son propre dossier avant le reste du projet.
  func sites(of session: Session) -> [Site] {
    let own = sites.filter { session.isInside($0.folder) }.max { $0.folder.count < $1.folder.count }
    let project = own?.projectId ?? self.project(of: session)?.id
    let mine = sites.filter { $0.projectId == project }
    let rank = { (site: Site) in (site.page ? 0 : 2) + (site.folder == own?.folder ? 0 : 1) }
    return mine.sorted { rank($0) == rank($1) ? $0.port < $1.port : rank($0) < rank($1) }
  }

  func sessions(around site: Site) -> [Session] {
    let near = (sessions ?? []).filter { $0.kind.talks && $0.state == .running && sites(of: $0).contains(site) }
    return near.filter { $0.isInside(site.folder) } + near.filter { !$0.isInside(site.folder) }
  }

  // MARK: Comptes

  func candidates(_ tool: ToolId) -> [Advisor.Candidate] {
    let refused = Set((sessions ?? []).filter { $0.limited && $0.kind.rawValue == tool.rawValue }.compactMap { account(of: $0)?.id })
    return (accounts?.accounts ?? []).filter { $0.tool == tool }.map { account in
      .init(account: account, usage: usage?.accounts.first { $0.accountId == account.id }, refused: refused.contains(account.id))
    }
  }

  func advice(for tool: ToolId) -> Advisor.Advice? { Advisor.advise(candidates(tool), nowMs: Format.ms(.now)) }

  /// Compte dont une session se sert : le sien, sinon celui par défaut de l'outil.
  func account(of session: Session) -> Account? {
    accounts?.accounts.first { account in session.accountId.map { $0 == account.id } ?? (account.tool.rawValue == session.kind.rawValue && account.default) }
  }

  func weight(of session: String) -> SessionUsage? { usage?.sessions.first { $0.sessionId == session } }
}

/// Serveur dont l'accès a disparu du Trousseau.
private struct NoWire: Wire {
  func send(_ request: WireRequest) async throws -> Data { throw Failure("unauthorized") }
  func open(_ request: WireRequest) async throws -> any WireSocket { throw Failure("unauthorized") }
}
