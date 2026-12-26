#if !os(watchOS)
import Foundation

/// Un serveur imaginaire, dans l'app : pour l'essayer sans rien installer, et pour les captures. Il part
/// de vraies réponses de l'agent (apps/ios/Demo) et réagit aux gestes. Aucune requête ne sort de l'iPhone.
public actor DemoServer: Wire {
  private let folder: URL
  /// Durée d'une étape. Zéro pour les tests.
  private let pace: Duration
  private let shift: Int
  var sessions: [Session] = []
  var chats: [String: Chat] = [:]
  private var step: [String: LiveStep] = [:]
  var since: [String: Int] = [:]
  private var queues: [String: Queue] = [:]
  private var typed: [String: String] = [:]
  private var merged: Set<Int> = []
  /// Copies de travail ouvertes pendant la visite, et celles qui ont été retirées.
  private var copies: [Worktree] = []
  private var removed: Set<String> = []
  /// Ce qui a été enregistré pendant la visite, et le dernier commit.
  private var saved: Set<String> = []
  private var commit: GitCommit?
  private var push = PushStatus(activity: false, registered: false)
  private var voice = VoiceStatus()
  private var listeners: [Int: AsyncStream<WireMessage>.Continuation] = [:]
  /// Ce que la visite a changé aux tâches, aux demandes, aux états gardés et aux tickets.
  var routines: [Routine]?
  var prompts: [SavedPrompt]?
  var points: [String: [RestorePoint]] = [:]
  var taken: [Int: String] = [:]
  var count = 0
  private var started = false

  public init(folder: URL, pace: Duration = .milliseconds(900), now: Date = .now) {
    self.folder = folder
    self.pace = pace
    struct Recorded: Decodable { var at_ms: Int }
    let recorded = (try? Data(contentsOf: folder.appending(path: "recorded.json")))
      .flatMap { try? JSONDecoder().decode(Recorded.self, from: $0) }
    shift = Format.ms(now) - (recorded?.at_ms ?? Format.ms(now))
  }

  // MARK: Réponses enregistrées

  /// Une réponse, ramenée au présent.
  func recorded(_ name: String) throws -> Data {
    guard let text = try? String(contentsOf: folder.appending(path: "\(name).json"), encoding: .utf8) else {
      throw Failure("not_found")
    }
    let moved = text.replacing(/_ms": (\d{13})/) { "_ms\": \((Int($0.1) ?? 0) + shift)" }
    let days = shift / 86_400_000
    guard days != 0 else { return Data(moved.utf8) }
    let format = DateFormatter()
    (format.locale, format.timeZone, format.dateFormat) = (Locale(identifier: "en_US_POSIX"), .gmt, "yyyy-MM-dd")
    let dated = moved.replacing(/"date": "(\d{4}-\d{2}-\d{2})"/) { match in
      let day = format.date(from: String(match.1))?.addingTimeInterval(Double(days) * 86_400)
      return "\"date\": \"\(day.map(format.string) ?? String(match.1))\""
    }
    return Data(dated.utf8)
  }

  func load<T: Decodable>(_ name: String, _ type: T.Type = T.self) throws -> T {
    try RelayAPI.decode(from: recorded(name))
  }

  var now: Int { Format.ms(.now) }

  private func start() throws {
    guard !started else { return }
    started = true
    sessions = try load("sessions")
    for session in sessions where session.kind.talks {
      chats[session.id] = try load("chat-\(session.id)", Chat.self)
      since[session.id] = session.lastActivityMs ?? now
    }
    step["demo-1"] = LiveStep(action: .edit, text: "src/components/Reservation.astro")
    addWorker()
    var stopped = sessions[0]
    (stopped.id, stopped.name, stopped.state) = ("demo-7", "Photos allégées", .interrupted)
    (stopped.working, stopped.waiting, stopped.agents) = (nil, false, [])
    stopped.lastActivityMs = now - 26 * 3_600_000
    sessions.append(stopped)
    chats["demo-7"] = Chat(agents: [], busy: false, epoch: "demo", full: true, hasEarlier: false, items: [
      item(1, .user(.init(images: 0, text: "Allège les photos de l’atelier sans perte visible"))),
      item(2, .assistant(.init(streaming: false, text: "Douze photos sur vingt sont converties. Il reste la galerie."))),
    ], removed: [], requests: [], revision: 1, state: .interrupted)
  }

  /// Une session qui avance toute seule, étape après étape.
  private func addWorker() {
    let id = "demo-6"
    var session = sessions[0]
    (session.id, session.name, session.cwd) = (id, "Page d’accueil", "/home/demo/projets/atelier-velo")
    (session.working, session.waiting, session.agents) = (true, false, [])
    (session.createdAtMs, session.lastActivityMs) = (now - 7 * 60_000, now)
    sessions.insert(session, at: 0)
    since[id] = now - 4 * 60_000 - 12_000
    let tasks = ["Lire la page actuelle", "Écrire l’en-tête", "Ajouter les horaires", "Relier le formulaire", "Lancer les tests"]
    chats[id] = Chat(agents: [], busy: true, epoch: "demo", full: true, hasEarlier: false, items: [
      item(1, .user(.init(images: 0, text: "Refais la page d’accueil : les horaires en haut, puis la réservation.")), ago: 252_000),
      item(2, .assistant(.init(streaming: false, text: "Je pars de la page actuelle et je garde ses textes.")), ago: 246_000),
      item(3, .tool(tool(.tasks, "TodoWrite", nil, tasks: states(tasks, done: 1))), ago: 240_000),
      item(4, .tool(tool(.read, "Read", "src/pages/index.astro", .done, ms: 300)), ago: 236_000),
      item(5, .tool(tool(.edit, "Edit", "src/components/Entete.astro", .running)), ago: 60_000),
    ], removed: [], requests: [], revision: 1, state: .ready)
    step[id] = LiveStep(action: .edit, text: "src/components/Entete.astro")
    let steps: [(ToolAction, String, String, Int)] = [
      (.edit, "Edit", "src/components/Horaires.astro", 2), (.read, "Read", "src/horaires.ts", 2),
      (.edit, "Edit", "src/components/Reservation.astro", 3), (.command, "Bash", "npm run build", 4),
      (.command, "Bash", "npm test", 4),
    ]
    guard pace > .zero else { return }
    _ = Task {
      for (index, (action, name, subject, done)) in steps.enumerated() {
        try await Task.sleep(for: pace * 9)
        self.change(id) { chat in
          Self.settle(&chat)
          chat.items.append(self.item(6 + index, .tool(self.tool(action, name, subject, .running))))
          if case .tool(var list) = chat.items[2].content {
            list.tasks = self.states(tasks, done: done)
            chat.items[2].content = .tool(list)
          }
        }
        step[id] = LiveStep(action: action, text: subject)
      }
      try await Task.sleep(for: pace * 9)
      self.finish(id, "La page d’accueil est prête. Les horaires ouvrent la page, la réservation suit.\n\n- **5 tests** passent\n- aucun texte n’a été perdu")
    }
  }

  // MARK: Fabrique

  private func item(_ order: Int, _ content: ChatContent, ago: Int = 0) -> ChatItem {
    ChatItem(atMs: now - ago, content: content, id: "demo-item-\(order)-\(count)", order: order)
  }

  private func tool(_ action: ToolAction, _ name: String, _ subject: String?, _ state: ToolState = .done, ms: Int? = nil, tasks: [ChatTask] = []) -> ChatTool {
    ChatTool(action: action, answers: [], durationMs: ms, files: [], name: name, outputTruncated: false, state: state, subject: subject, tasks: tasks)
  }

  private func states(_ tasks: [String], done: Int) -> [ChatTask] {
    tasks.enumerated().map { ChatTask(label: $1, state: $0 < done ? .done : $0 == done ? .active : .pending) }
  }

  private static func settle(_ chat: inout Chat, _ state: ToolState = .done) {
    for index in chat.items.indices {
      if case .tool(var tool) = chat.items[index].content, tool.state == .running {
        tool.state = state
        tool.durationMs = tool.durationMs ?? 900
        chat.items[index].content = .tool(tool)
      }
    }
  }

  private func change(_ id: String, _ body: (inout Chat) -> Void) {
    guard var chat = chats[id] else { return }
    body(&chat)
    chat.revision += 1
    chats[id] = chat
    if let index = sessions.firstIndex(where: { $0.id == id }) {
      sessions[index].waiting = !chat.requests.isEmpty
      sessions[index].working = chat.busy
      sessions[index].lastActivityMs = now
    }
    announce(.chat, id)
    announce(.sessions, id)
  }

  func announce(_ topic: Topic, _ id: String? = nil) {
    let event = ServerEvent.changed(.init(id: id, topic: topic))
    guard let data = try? RelayAPI.encoder.encode(event) else { return }
    for listener in listeners.values { listener.yield(.text(String(decoding: data, as: UTF8.self))) }
  }

  private func finish(_ id: String, _ text: String) {
    change(id) { chat in
      Self.settle(&chat)
      chat.items.append(self.item((chat.items.last?.order ?? 0) + 1, .assistant(.init(streaming: false, text: text))))
      chat.busy = false
    }
    (step[id], since[id]) = (nil, now)
    next(id)
  }

  /// Écrit la réponse par morceaux, comme un vrai modèle.
  private func speak(_ id: String, _ text: String) async throws {
    let order = (chats[id]?.items.last?.order ?? 0) + 1
    let words = text.split(separator: " ", omittingEmptySubsequences: false)
    count += 1
    let spoken = item(order, .assistant(.init(streaming: true, text: "")))
    change(id) { $0.items.append(spoken) }
    for end in stride(from: 4, to: words.count + 4, by: 4) {
      try await Task.sleep(for: pace / 6)
      let part = words.prefix(end).joined(separator: " ")
      change(id) { chat in
        guard let index = chat.items.firstIndex(where: { $0.id == spoken.id }) else { return }
        chat.items[index].content = .assistant(.init(streaming: end < words.count, text: part))
      }
    }
    change(id) { $0.busy = false }
    (step[id], since[id]) = (nil, now)
    next(id)
  }

  // MARK: À la suite

  /// Envoie la demande suivante, quand rien ne travaille ni n'attend.
  private func next(_ id: String) {
    guard let chat = chats[id], !chat.busy, chat.requests.isEmpty, let queue = queues[id], queue.hold == nil, let item = queue.items.first else { return }
    line(id) { $0.items.removeFirst() }
    said(id, SendMessage(images: item.images, text: item.text))
  }

  @discardableResult private func line(_ id: String, _ body: (inout Queue) -> Void) -> Queue {
    var queue = queues[id] ?? Queue(items: [])
    body(&queue)
    if queue.items.isEmpty { queue.hold = nil }
    queues[id] = queue
    if let index = sessions.firstIndex(where: { $0.id == id }) { (sessions[index].queued, sessions[index].queueHold) = (queue.items.count, queue.hold) }
    announce(.chat, id)
    announce(.sessions, id)
    return queue
  }

  // MARK: Réactions

  private func said(_ id: String, _ message: SendMessage) {
    count += 1
    since[id] = now
    change(id) { chat in
      chat.busy = true
      chat.items.append(self.item((chat.items.last?.order ?? 0) + 1, .user(.init(images: message.images.count, text: message.text))))
    }
    _ = Task {
      try await Task.sleep(for: pace)
      if let lead = sessions.first(where: { $0.id == id }), lead.team, !sessions.contains(where: { $0.lead == id }) {
        return try await gather(around: lead)
      }
      let order = (chats[id]?.items.last?.order ?? 0) + 1
      count += 1
      step[id] = LiveStep(action: .read, text: "README.md")
      change(id) { $0.items.append(self.item(order, .tool(self.tool(.read, "Read", "README.md", .running)))) }
      try await Task.sleep(for: pace * 2)
      change(id) { Self.settle(&$0) }
      try await speak(id, "Ceci est la démonstration : aucun agent ne tourne et rien n’est envoyé.\n\nAvec votre serveur, Claude Code ou Codex répondrait ici, et vous suivriez son travail étape par étape.")
    }
  }

  private func answered(_ id: String, _ request: String, _ reply: ChatReply) throws {
    guard let ask = chats[id]?.requests.first(where: { $0.id == request }) else { throw Failure("request_closed") }
    var allowed = true
    if case .choice(let choice) = reply {
      switch ask.content {
      case .approval(let content): allowed = content.choices.first { $0.id == choice.id }?.effect.allows ?? false
      case .plan(let content): allowed = content.choices.first { $0.id == choice.id }?.effect.allows ?? false
      default: break
      }
    }
    if case .dismiss = reply { allowed = false }
    since[id] = now
    change(id) { chat in
      chat.requests.removeAll { $0.id == request }
      Self.settle(&chat, allowed ? .done : .denied)
      if case .approval(let content) = ask.content, allowed, let index = chat.items.lastIndex(where: { if case .tool = $0.content { true } else { false } }), case .tool(var tool) = chat.items[index].content {
        tool.files = content.tool.files
        chat.items[index].content = .tool(tool)
      }
    }
    _ = Task {
      try await Task.sleep(for: pace)
      try await speak(id, allowed ? "C’est fait. Je continue avec la suite et je vous préviens dès que les tests sont passés." : "Très bien, je n’y touche pas. Dites-moi comment vous préférez avancer.")
    }
  }

  private func live() -> Live {
    let lines = sessions.compactMap { session -> LiveLine? in
      guard session.state == .running, let chat = chats[session.id] else { return nil }
      // Un sous-agent qui travaille encore compte, comme pour l'agent.
      let works = chat.busy || session.agents.contains { $0.state == .running }
      let mood: LiveMood = !chat.requests.isEmpty ? .asking : works ? .working : .done
      var tasks: LiveTasks?
      if mood == .working, let list = WorkSummary(chat.items).tasks.nonEmpty {
        tasks = LiveTasks(current: list.first { $0.state == .active }?.label, done: list.count { $0.state == .done }, total: list.count)
      }
      return LiveLine(
        agents: session.agents.count { $0.state == .running }, folder: session.place, kind: session.kind, mood: mood,
        name: session.name, session: session.id, sinceMs: since[session.id] ?? now, step: mood == .done ? nil : step[session.id],
        tasks: tasks, workedMs: mood == .done ? 48_000 : nil)
    }
    let rank: [LiveMood] = [.asking, .working, .limited, .done]
    let sorted = lines.sorted { (rank.firstIndex(of: $0.mood) ?? 9, -$0.sinceMs) < (rank.firstIndex(of: $1.mood) ?? 9, -$1.sinceMs) }
    let waiting = lines.count { $0.mood == .asking }
    let asking = sorted.last { $0.mood == .asking }
    let ask = asking.flatMap { line in
      chats[line.session]?.requests.first.map { LiveAsk(atMs: $0.atMs, content: $0.content.brief, others: waiting - 1, request: $0.id, session: line.session) }
    }
    return Live(
      ask: ask, atMs: now, lines: Array(sorted.prefix(4)), more: max(0, sorted.count - 4), server: "atelier",
      waiting: waiting, working: lines.count { $0.mood == .working })
  }

  // MARK: Routes

  func answer(_ value: some Encodable) throws -> Data { try RelayAPI.encoder.encode(value) }

  /// Seul le projet principal a du travail en cours.
  private func changes(_ id: String, _ folder: String?) throws -> Changes {
    guard folder == nil, id == "projet-atelier-velo" else {
      let copy = copies.first { $0.path == folder }
      return Changes(branch: copy?.branch ?? "main", files: [], truncated: false, unfinished: false)
    }
    var changes = try load("changes-atelier-velo", Changes.self)
    changes.files.removeAll { saved.contains($0.path) }
    changes.head = commit?.hash ?? changes.head
    return changes
  }

  private func summary(_ git: GitSummary?, _ commit: GitCommit) throws -> GitSummary? {
    guard var git else { return nil }
    let left = try changes("projet-atelier-velo", nil).files
    (git.staged, git.modified, git.untracked) = (0, left.count { $0.change != .untracked }, left.count { $0.change == .untracked })
    (git.head, git.lastCommit) = (commit.shortHash, commit)
    return git
  }

  public func send(_ request: WireRequest) async throws -> Data {
    try start()
    if pace > .zero { try await Task.sleep(for: pace / 12) }
    func body<T: Decodable>(_ type: T.Type) throws -> T { try RelayAPI.decode(type, from: request.body ?? Data()) }
    let path = request.path.split(separator: "/").dropFirst().map { String($0).removingPercentEncoding ?? String($0) }
    let id = path.count > 1 ? path[1] : ""
    if let data = try features(request, path) { return data }

    switch (request.method, path.first ?? "", path.count) {
    case ("GET", "sessions", 1): return try answer(sessions)
    case ("GET", "live", _): return try answer(live())
    case ("POST", "pairing", _): return try answer(DeviceCredentials(deviceId: "demo", token: "demo"))
    case ("POST", "sessions", 1): return try answer(open(body(CreateSession.self)))
    case (_, "sessions", _): return try session(request, id, Array(path.dropFirst(2)))
    case ("GET", "projects", 1):
      guard let commit else { return try recorded("projects") }
      var projects = try load("projects", [Project].self)
      for index in projects.indices where projects[index].name == "atelier-velo" { projects[index].git = try summary(projects[index].git, commit) }
      return try answer(projects)
    case ("GET", "projects", 2):
      var project = try load("project-\(id.dropFirst(7))", ProjectDetail.self)
      project.worktrees += copies.filter { $0.path.hasPrefix("\(Self.shelf)/\(project.name)-") }
      project.worktrees.removeAll { removed.contains($0.path) }
      if let commit, project.name == "atelier-velo" {
        project.git = try summary(project.git, commit)
        project.files.removeAll { saved.contains($0.path) }
      }
      return try answer(project)
    case ("DELETE", "projects", 3):
      let copy = request.query["path"] ?? ""
      guard !sessions.contains(where: { $0.isInside(copy) }) else { throw Failure("copy_in_use") }
      removed.insert(copy)
      announce(.projects)
      return try answer(RemovedCopy())
    case ("GET", "projects", 3) where path[2] == "changes": return try answer(changes(id, request.query["folder"]))
    case ("POST", "projects", 3) where path[2] == "commit":
      let wanted = try body(CommitChanges.self)
      let now = try changes(id, request.query["folder"])
      guard now.head == wanted.head, wanted.files.allSatisfy({ file in now.files.contains { $0.path == file.path && $0.stamp == file.stamp } }) else { throw Failure("changes_moved") }
      saved.formUnion(wanted.files.map(\.path))
      let hash = "5e1f0c\(saved.count)"
      let made = GitCommit(author: "Camille", committedAtMs: self.now, hash: hash, shortHash: hash, subject: wanted.message.split(separator: "\n").first.map(String.init) ?? "")
      commit = made
      announce(.projects)
      return try answer(made)
    case ("GET", "projects", 3): return try recorded("\(path[2])-\(id.dropFirst(7))")
    case ("GET", "projects", 4):
      guard let number = Int(path[3]), merged.contains(number) else { return try recorded("pull-\(path[3])") }
      var pull = try load("pull-\(number)", PullDetail.self)
      pull.state = .merged
      return try answer(pull)
    case ("GET", "pulls", _):
      var pulls = try load("pulls", Pulls.self)
      for index in pulls.repositories.indices { pulls.repositories[index].pulls.removeAll { merged.contains($0.number) } }
      return try answer(pulls)
    case ("POST", "projects", _):
      if path.last == "merge", let number = path.dropLast().last.flatMap({ Int($0) }) {
        merged.insert(number)
        return try answer(Merged(pending: false, state: .merged))
      }
      return Data()
    case ("GET", "accounts", _): return try answer(accounts())
    case ("GET", "usage", _): return try answer(usage())
    case ("POST", "voice", _): return try answer(Transcript(text: "Ajoute aussi les horaires du samedi."))
    case ("PUT", "voice", _):
      let chosen = try body(SetVoice.self)
      voice.voice = Voice(hasKey: chosen.key != nil, language: chosen.language, model: chosen.model, service: chosen.service, url: chosen.url ?? "")
      return try answer(voice)
    case ("DELETE", "voice", _):
      voice.voice = nil
      return try answer(voice)
    case ("GET", "voice", _): return try answer(voice)
    case ("GET", "push", _): return try answer(push)
    case ("PUT", "push", _):
      if id == "key" {
        let key = try body(PushKey.self)
        push.key = PushKeyInfo(keyId: key.keyId, teamId: key.teamId)
      } else { push.registered = true }
      return Data()
    case ("DELETE", "push", _):
      if id == "key" { push.key = nil }
      return Data()
    case ("POST", "push", _):
      let outcome = PushOutcome(accepted: false, atMs: now, reason: "Démonstration")
      push.last = outcome
      return try answer(outcome)
    case ("GET", _, 1): return try recorded(path[0])
    default: throw Failure("not_found")
    }
  }

  private func session(_ request: WireRequest, _ id: String, _ rest: [String]) throws -> Data {
    func body<T: Decodable>(_ type: T.Type) throws -> T { try RelayAPI.decode(type, from: request.body ?? Data()) }
    guard let index = sessions.firstIndex(where: { $0.id == id }) else { throw Failure("session_not_found") }
    switch (request.method, rest.first, rest.count) {
    case ("GET", nil, _): return try answer(sessions[index])
    case ("DELETE", nil, _):
      sessions.remove(at: index)
      chats[id] = nil
      announce(.sessions, id)
      return Data()
    case ("PATCH", nil, _):
      sessions[index].name = try body(RenameSession.self).name
    case ("POST", "reopen", _):
      sessions[index].state = .running
      sessions[index].working = false
      chats[id]?.state = .ready
      announce(.chat, id)
    case ("POST", "account", _):
      sessions[index].accountId = try body(SwitchAccount.self).accountId
      sessions[index].limited = false
    case ("GET", "chat", 1):
      guard var chat = chats[id] else { throw Failure("chat_unavailable") }
      chat.full = true
      return try answer(chat)
    case ("GET", "chat", 2): return try recorded("commands")
    case ("GET", "chat", 3): return try recorded("chat-\(id)-\(rest[2])")
    case ("GET", "queue", 1): return try answer(queues[id] ?? Queue(items: []))
    case ("POST", "queue", 1):
      let message = try body(AddToQueue.self)
      count += 1
      let item = QueuedMessage(atMs: now, id: "demo-queued-\(count)", images: message.images, resume: message.resume, text: message.text)
      let queue = line(id) { $0.items.insert(item, at: message.resume ? 0 : $0.items.count) }
      next(id)
      return try answer(queue)
    case ("PUT", "queue", 1):
      let paused = try body(SetQueue.self).paused
      let queue = line(id) { $0.hold = paused ? .paused : nil }
      next(id)
      return try answer(queue)
    case ("DELETE", "queue", 2):
      guard queues[id]?.items.contains(where: { $0.id == rest[1] }) == true else { throw Failure("queued_message_not_found") }
      return try answer(line(id) { $0.items.removeAll { $0.id == rest[1] } })
    case ("POST", "images", 1):
      count += 1
      return try answer(SavedImage(id: "demo-image-\(count)", path: ""))
    case ("POST", "chat", 2):
      if rest[1] == "messages" { said(id, try body(SendMessage.self)) } else {
        change(id) { chat in
          Self.settle(&chat, .stopped)
          chat.busy = false
          chat.items.append(self.item((chat.items.last?.order ?? 0) + 1, .notice(.init(kind: .interrupted))))
        }
        (step[id], since[id]) = (nil, now)
        line(id) { $0.hold = .paused }
      }
      return Data()
    case ("POST", "chat", 3):
      try answered(id, rest[2], body(ChatReply.self))
      return Data()
    default: throw Failure("not_found")
    }
    announce(.sessions, id)
    return try answer(sessions[index])
  }

  func open(_ request: CreateSession) throws -> Session {
    count += 1
    var session = sessions[0]
    session.id = "demo-new-\(count)"
    session.name = request.name ?? request.kind.toolName
    (session.kind, session.assistant, session.accountId) = (request.kind, request.assistant, request.accountId)
    session.cwd = request.cwd ?? "/home/demo"
    (session.projectPath, session.lead, session.team) = (nil, nil, request.team)
    if let copy = request.copy {
      let written = copy.name?.trimmingCharacters(in: .whitespaces) ?? ""
      settle(&session, in: written.isEmpty ? "relay-\(count)" : written)
      if !written.isEmpty { session.name = written }
    }
    (session.state, session.working, session.waiting, session.agents) = (.running, request.kind.talks ? false : nil, false, [])
    (session.createdAtMs, session.lastActivityMs, session.title) = (now, now, nil)
    sessions.insert(session, at: 0)
    if request.kind.talks {
      chats[session.id] = Chat(agents: [], busy: false, epoch: "demo-\(count)", full: true, hasEarlier: false, items: [], removed: [], requests: [], revision: 1, state: .ready)
      since[session.id] = now
    }
    announce(.sessions, session.id)
    return session
  }

  // MARK: Copies et équipe

  private static let shelf = "/home/demo/worktrees"

  /// Donne à la session sa copie du projet où elle devait s'ouvrir. Rend la branche.
  @discardableResult private func settle(_ session: inout Session, in name: String) -> String {
    let plain = name.lowercased().folding(options: .diacriticInsensitive, locale: nil)
    let branch = plain.split { !$0.isLetter && !$0.isNumber }.joined(separator: "-")
    let project = session.projectPath ?? session.cwd
    session.projectPath = project
    session.cwd = "\(Self.shelf)/\(Format.name(of: project))-\(branch)"
    copies.append(Worktree(branch: branch, main: false, path: session.cwd))
    announce(.projects)
    return branch
  }

  /// Celle qui dirige confie deux pages, puis apprend que chacune est finie.
  private func gather(around lead: Session) async throws {
    for (index, name) in ["Page des tarifs", "Page de contact"].enumerated() {
      var member = lead
      (member.id, member.name, member.lead, member.team) = ("\(lead.id)-\(index)", name, lead.id, false)
      (member.working, member.waiting, member.queued, member.createdAtMs, member.lastActivityMs) = (true, false, 0, now, now)
      let branch = settle(&member, in: name)
      chats[member.id] = Chat(agents: [], busy: true, epoch: "demo", full: true, hasEarlier: false, items: [
        item(1, .user(.init(images: 0, text: "Écris la \(name.lowercased())."))),
        item(2, .tool(tool(.edit, "Edit", "src/pages/\(name.split(separator: " ").last ?? "page").astro", .running))),
      ], removed: [], requests: [], revision: 1, state: .ready)
      (since[member.id], step[member.id]) = (now, LiveStep(action: .edit, text: name))
      sessions.append(member)
      announce(.sessions, member.id)
      let id = member.id
      _ = Task {
        try await Task.sleep(for: pace * (12 + 8 * index))
        finish(id, "La \(name.lowercased()) est prête, dans un commit de sa branche.")
        try await Task.sleep(for: pace * 2)
        guard chats[lead.id] != nil else { return }
        let notice = QueuedMessage(atMs: now, id: "\(id)-fin", text: "Relay : « \(name) » a rendu la main (branche \(branch)).")
        line(lead.id) { $0.items.append(notice) }
        next(lead.id)
      }
    }
    try await speak(lead.id, "Je confie deux pages à deux agents, chacun dans sa copie du projet. Je relis leur travail dès qu’ils ont fini.")
  }

  /// Un second compte, pour que le conseil ait un choix à faire.
  private func accounts() throws -> Accounts {
    var accounts = try load("accounts", Accounts.self)
    if var second = accounts.accounts.first(where: { $0.tool == .claude }) {
      (second.id, second.label, second.default, second.plan) = ("claude-atelier", "Atelier", false, "pro")
      accounts.accounts.insert(second, at: 1)
    }
    if let codex = accounts.accounts.firstIndex(where: { $0.tool == .codex }) { accounts.accounts[codex].login = .loggedIn }
    return accounts
  }

  private func usage() throws -> Usage {
    var usage = try load("usage", Usage.self)
    if var second = usage.accounts.first(where: { $0.tool == .claude }) {
      second.accountId = "claude-atelier"
      second.daily = second.daily.enumerated().filter { $0.offset % 3 == 0 }.map(\.element)
      if var limits = second.rateLimits {
        for index in limits.limits.indices { limits.limits[index].usedPercent = index == 0 ? 12 : 31 }
        second.rateLimits = limits
      }
      usage.accounts.insert(second, at: 1)
    }
    return usage
  }

  // MARK: Flux

  public func open(_ request: WireRequest) async throws -> any WireSocket {
    try start()
    count += 1
    let number = count
    let (stream, output) = AsyncStream<WireMessage>.makeStream()
    guard request.path.hasSuffix("/stream") else {
      listeners[number] = output
      return DemoSocket(stream: stream, output: output) { _ in }
    }
    let id = request.path.split(separator: "/").dropFirst(2).first.map(String.init) ?? ""
    if request.path.hasPrefix("/v1/ports/") {
      let site = try String(contentsOf: folder.appending(path: "site.html"), encoding: .utf8)
      let visit = DemoVisit()
      return DemoSocket(stream: stream, output: output) { data in
        guard let answer = await visit.answer(data, site) else { return }
        output.yield(.data(answer))
        output.finish()
      }
    }
    let columns = request.query["cols"].flatMap(Int.init) ?? 60
    let rows = request.query["rows"].flatMap(Int.init) ?? 32
    let hello = ServerMessage.hello(.init(cols: columns, epoch: "demo", resumed: false, rows: rows, sessionId: id))
    let clear = ServerMessage.snapshot(.init(cols: columns, rows: rows))
    for message in [hello, clear] { output.yield(.text(String(decoding: try RelayAPI.encoder.encode(message), as: UTF8.self))) }
    output.yield(.data(TerminalFrame(kind: .snapshot, position: 0, bytes: Data("\u{1b}[H\u{1b}[2J\(screen(id, columns))".utf8)).encoded))
    return DemoSocket(stream: stream, output: output) { data in await self.type(id, data, output) }
  }

  /// Ce que montrerait le terminal, à la largeur de cet écran.
  private func screen(_ id: String, _ columns: Int) -> String {
    struct Screen: Decodable { var screen: Data }
    guard let chat = chats[id] else {
      return (try? load("screen-\(id)", Screen.self).screen).map { String(decoding: $0, as: UTF8.self) + " " } ?? Self.shell
    }
    var lines = ["", "\u{1b}[1mDémonstration\u{1b}[0m \u{1b}[2mrien n’est exécuté\u{1b}[0m", ""]
    for item in chat.items {
      switch item.content {
      case .user(let said): lines += Self.wrap(said.text, columns, "\u{1b}[36m>\u{1b}[0m") + [""]
      case .assistant(let said): lines += Self.wrap(said.text, columns, "\u{1b}[32m●\u{1b}[0m") + [""]
      case .tool(let tool): lines += Self.wrap(tool.title ?? LiveStep(action: tool.action, text: tool.subject).sentence, columns, "\u{1b}[34m●\u{1b}[0m") + [""]
      default: break
      }
    }
    return lines.joined(separator: "\r\n") + "\r\n" + Self.prompt
  }

  private static let prompt = "\u{1b}[36m>\u{1b}[0m "
  private static let shell = "\u{1b}[36m~\u{1b}[0m $ "

  /// Coupe aux espaces. La suite s'aligne sous le texte, pas sous la marque.
  static func wrap(_ text: String, _ columns: Int, _ mark: String) -> [String] {
    let width = max(12, columns - 2)
    var lines: [String] = []
    for paragraph in text.split(separator: "\n") {
      var line = ""
      for word in paragraph.split(separator: " ") {
        if !line.isEmpty, line.count + 1 + word.count > width {
          lines.append(line)
          line = ""
        }
        line += line.isEmpty ? String(word) : " \(word)"
      }
      lines.append(line)
    }
    return lines.enumerated().map { ($0 == 0 ? mark : " ") + " " + $1 }
  }

  /// Un écho, et une réponse à Entrée : assez pour essayer le clavier.
  private func type(_ id: String, _ data: Data, _ output: AsyncStream<WireMessage>.Continuation) {
    func write(_ text: String) { output.yield(.data(TerminalFrame(kind: .output, position: 0, bytes: Data(text.utf8)).encoded)) }
    let text = String(decoding: data, as: UTF8.self)
    if text == "\r" {
      let line = typed[id] ?? ""
      typed[id] = ""
      let next = chats[id] == nil ? Self.shell : Self.prompt
      write(line.isEmpty ? "\r\n\(next)" : "\r\n\u{1b}[2mDémonstration : « \(line) » n’a pas été exécuté\u{1b}[0m\r\n\(next)")
    } else if text == "\u{7f}" {
      if typed[id]?.isEmpty == false {
        typed[id]?.removeLast()
        write("\u{8} \u{8}")
      }
    } else if !text.contains("\u{1b}") {
      typed[id, default: ""] += text
      write(text)
    }
  }
}

/// Une connexion vers l'app de démonstration : une demande, sa page, et c'est fini.
private actor DemoVisit {
  private var asked = Data()

  func answer(_ part: Data, _ site: String) -> Data? {
    asked.append(part)
    guard let end = asked.firstRange(of: Data("\r\n\r\n".utf8)) else { return nil }
    let path = String(decoding: asked[..<end.lowerBound], as: UTF8.self).split(separator: " ").dropFirst().first ?? "/"
    let page: String? = switch path {
    case "/": site
    case "/tarifs": site.replacingOccurrences(of: "data-page=\"accueil\"", with: "data-page=\"tarifs\"")
    default: nil
    }
    let body = Data((page ?? "Introuvable").utf8)
    let head = "HTTP/1.1 \(page == nil ? "404 Not Found" : "200 OK")\r\nContent-Type: \(page == nil ? "text/plain" : "text/html"); charset=utf-8\r\nContent-Length: \(body.count)\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
    return Data(head.utf8) + body
  }
}

private final class DemoSocket: WireSocket {
  private let box: Box
  private let output: AsyncStream<WireMessage>.Continuation
  private let typed: @Sendable (Data) async -> Void

  init(stream: AsyncStream<WireMessage>, output: AsyncStream<WireMessage>.Continuation, typed: @escaping @Sendable (Data) async -> Void) {
    (box, self.output, self.typed) = (Box(stream), output, typed)
  }

  func receive() async throws -> WireMessage {
    guard let message = await box.next() else { throw CancellationError() }
    return message
  }
  func send(_ message: WireMessage) async throws { if case .data(let data) = message { await typed(data) } }
  func ping() async throws {}
  func close() { output.finish() }

  private actor Box {
    private let stream: AsyncStream<WireMessage>
    init(_ stream: AsyncStream<WireMessage>) { self.stream = stream }
    func next() async -> WireMessage? { for await message in stream { return message }; return nil }
  }
}

extension Array {
  var nonEmpty: Self? { isEmpty ? nil : self }
}

extension RequestContent {
  /// La même demande, telle que l'agent la résume pour la Dynamic Island.
  public var brief: LiveAskContent {
    switch self {
    case .approval(let ask):
      let files = ask.tool.files
      return .approval(.init(
        action: ask.tool.action, added: files.isEmpty ? nil : files.reduce(0) { $0 + $1.added }, choices: ask.choices, partial: false,
        removed: files.isEmpty ? nil : files.reduce(0) { $0 + $1.removed }, subject: ask.tool.subject, title: ask.tool.title, tool: ask.tool.name))
    case .questions(let ask):
      guard let first = ask.questions.first else { return .unknown }
      return .question(.init(id: first.id, options: first.options.map(\.label), partial: ask.questions.count > 1 || first.multiple, text: first.question))
    case .folder(let ask): return .folder(.init(choices: ask.choices, path: ask.path))
    case .plan(let ask): return .plan(.init(choices: ask.choices, excerpt: String(ask.plan.prefix(140)), partial: true))
    case .unknown: return .unknown
    }
  }
}
#endif
