import Foundation
import Testing
@testable import RelayKit

/// Un serveur de poche : il compte ce qui lui est envoyé, et peut refuser ou se taire.
private actor FakeAgent: Wire {
  var session = Session(cols: 80, createdAtMs: 0, cwd: "/tmp/p", id: "s", kind: .claude, name: "Essai", rows: 24, state: .running, viewers: 0)
  var ask: LiveAsk?
  var reachable = true
  /// Code d'erreur de la prochaine écriture, par chemin.
  var failing: [String: String] = [:]
  private(set) var posts: [String] = []

  func set(working: Bool) { session.working = working }
  func set(ask: LiveAsk) { self.ask = ask }
  func set(reachable: Bool) { self.reachable = reachable }
  func fail(_ path: String, _ code: String) { failing[path] = code }

  func send(_ request: WireRequest) async throws -> Data {
    guard reachable else { throw Failure.offline }
    if request.method == "GET" {
      if request.path == "/v1/sessions" { return try JSONEncoder().encode([session]) }
      return try JSONEncoder().encode(Live(ask: ask, atMs: 0, lines: [], more: 0, server: "x", waiting: ask == nil ? 0 : 1, working: 0))
    }
    let path = String(request.path.split(separator: "/").suffix(from: 3).joined(separator: "/"))
    // Laisse au second envoi le temps d'arriver pendant le premier.
    try await Task.sleep(for: .milliseconds(20))
    posts.append(path)
    if let code = failing.removeValue(forKey: path) { throw Failure(code) }
    return path == "queue" ? try JSONEncoder().encode(Queue(items: [])) : Data()
  }

  func open(_ request: WireRequest) async throws -> any WireSocket { throw Failure.offline }
}

private final class Ledger: @unchecked Sendable {
  private let lock = NSLock()
  private var data: Data?
  var saved: Data? { lock.withLock { data } }
  func courier() -> Courier { Courier(saved: saved) { new in self.lock.withLock { self.data = new } } }
}

private func parcel(_ action: WristParcel.Action = .say("continue")) -> WristParcel {
  WristParcel(server: "srv", session: "s", action: action, label: "continue")
}

@Suite struct CourierTests {
  private let agent = FakeAgent()
  private let ledger = Ledger()
  var api: RelayAPI { RelayAPI(agent) }

  @Test func theSameParcelLeavesOnce() async {
    let courier = ledger.courier()
    let one = parcel()
    async let first = courier.deliver(one, through: api, guarded: false)
    async let second = courier.deliver(one, through: api, guarded: false)
    let outcomes = await [first, second]
    #expect(outcomes == [.sent, .sent])
    // Après un redémarrage de l'app, le registre s'en souvient.
    #expect(await ledger.courier().deliver(one, through: api, guarded: false) == .sent)
    #expect(await agent.posts == ["chat/messages"])
  }

  @Test func aWorkingToolGetsItInTheQueue() async {
    await agent.set(working: true)
    #expect(await ledger.courier().deliver(parcel(), through: api, guarded: false) == .queued)
    #expect(await agent.posts == ["queue"])
  }

  @Test func anOlderAgentWithoutAQueueStillGetsIt() async {
    await agent.set(working: true)
    await agent.fail("queue", "route_not_found")
    #expect(await ledger.courier().deliver(parcel(), through: api, guarded: false) == .sent)
    #expect(await agent.posts == ["queue", "chat/messages"])
  }

  @Test func aPendingQuestionSendsItToTheQueue() async {
    await agent.fail("chat/messages", "request_pending")
    #expect(await ledger.courier().deliver(parcel(), through: api, guarded: false) == .queued)
  }

  @Test func nothingLeftSoItMayBeTriedAgain() async {
    let courier = ledger.courier()
    let one = parcel()
    await agent.set(reachable: false)
    guard case .notSent = await courier.deliver(one, through: api, guarded: false) else { Issue.record("annoncé parti"); return }
    await agent.set(reachable: true)
    #expect(await courier.deliver(one, through: api, guarded: false) == .sent)
  }

  @Test func anUnansweredSendIsNeverRepeated() async {
    let courier = ledger.courier()
    let one = parcel()
    await agent.fail("chat/messages", "timeout")
    #expect(await courier.deliver(one, through: api, guarded: false) == .uncertain)
    #expect(await courier.deliver(one, through: api, guarded: false) == .uncertain)
    #expect(await agent.posts.count == 1)
  }

  @Test func aRefusalIsNotASend() async {
    await agent.fail("chat/messages", "tool_closed")
    #expect(await ledger.courier().deliver(parcel(), through: api, guarded: false) == .refused(Failure("tool_closed").what))
  }

  private func approval(partial: Bool) -> LiveAsk {
    LiveAsk(
      atMs: 0,
      content: .approval(.init(
        action: .command, choices: [.init(effect: .allowOnce, id: "allow"), .init(effect: .deny, id: "deny")], partial: partial,
        subject: "npm test", tool: "Bash")),
      others: 0, request: "r", session: "s")
  }

  @Test(arguments: [(false, false, true), (true, false, false), (false, true, false)])
  func theWristNeverAllowsWhatThePhoneMustSee(partial: Bool, guarded: Bool, passes: Bool) async {
    let ask = approval(partial: partial)
    await agent.set(ask: ask)
    #expect(WristAsk(ask, guarded: guarded).onPhone == !passes)
    #expect(WristAsk(ask, guarded: guarded).replies.map(\.id) == (passes ? ["allow", "deny"] : []))
    // Même si la montre le demandait, avec un état périmé, l'iPhone refuse.
    let outcome = await ledger.courier().deliver(parcel(.reply(request: "r", .choice(.init(id: "allow")))), through: api, guarded: guarded)
    #expect(outcome.delivered == passes)
    #expect(await agent.posts.isEmpty == !passes)
  }

  @Test func aRequestAnsweredElsewhereIsNotAnswered() async {
    let outcome = await ledger.courier().deliver(parcel(.reply(request: "ancienne", .choice(.init(id: "allow")))), through: api, guarded: false)
    #expect(!outcome.delivered)
    #expect(await agent.posts.isEmpty)
  }

  @Test func aDictatedSentenceAnswersTheQuestionAsked() async {
    let ask = LiveAsk(atMs: 0, content: .question(.init(id: "q", options: [], partial: false, text: "Quel nom ?")), others: 0, request: "r", session: "s")
    let session = WristSession(id: "s", name: "Essai", ask: WristAsk(ask, guarded: true))
    let action = session.dictated("Atelier")
    #expect(action == .reply(request: "r", .answers(.init(answers: ["q": ["Atelier"]]))))
    await agent.set(ask: ask)
    #expect(await ledger.courier().deliver(parcel(action), through: api, guarded: true) == .sent)
    #expect(WristSession(id: "s", name: "Essai").dictated("Atelier") == .say("Atelier"))
  }
}

@Suite struct WristStateTests {
  @Test func showsTheQuestionFirstThenWhatFinished() async throws {
    let api = RelayAPI(DemoServer(folder: Fixtures.folder, pace: .zero))
    let state = try await WristState.read(api, server: "demo", guarded: false)
    let asked = try #require(await api.live().ask)
    let first = try #require(state.sessions.first)
    #expect(first.id == asked.session)
    #expect(first.ask?.request == asked.request)
    #expect(state.sessions.count <= WristState.shown)
    // Les questions, puis les sessions finies, puis le reste.
    let ranks = state.sessions.map { $0.mood == .asking ? 0 : $0.mood == .done ? 1 : 2 }
    #expect(ranks == ranks.sorted())
    #expect(ranks.first == 0 && ranks.last != 0, "\(state.sessions.map { "\($0.id) \($0.mood?.rawValue ?? "-")" })")
    // Une seule demande se règle au poignet : celle que le serveur met en avant.
    #expect(state.sessions.filter { $0.mood == .asking }.dropFirst().allSatisfy { $0.ask?.onPhone == true })
    #expect(state.sessions.allSatisfy { !$0.reply.contains("**") })
    #expect(state.sessions.contains { !$0.excerpt.isEmpty && $0.excerpt.count <= 140 })
    // Le tout tient dans un envoi à la montre.
    let packet = WristPacket.pack(WristAnswer(state: state))
    #expect((packet["relay"] as? Data).map { $0.count < 60_000 } == true)
    #expect(WristPacket.open(packet, as: WristAnswer.self)?.state == state)
  }

  @Test func readsWithoutMarks() {
    #expect(WristState.plain("## Fait\n\n**12 tests** passent sur `main`\n```\nok\n```") == "Fait\n\n12 tests passent sur main\nok")
    #expect(WristState.cut("abcdefgh", 5) == "abcd…")
  }
}

@Suite struct WristOrderTests {
  @Test func finishedComesBeforeTheMerelyRecent() async throws {
    let agent = Listing()
    let state = try await WristState.read(RelayAPI(agent), server: "x", guarded: false)
    #expect(state.sessions.map(\.id) == ["fini", "récente", "ancienne"])
    #expect(state.sessions.first?.mood == .done)
  }
}

/// Trois sessions au repos, dont une vient de finir. Une interrompue et un terminal ne se montrent pas.
private actor Listing: Wire {
  private func session(_ id: String, at: Int, kind: SessionKind = .claude, state: SessionState = .running) -> Session {
    Session(cols: 80, createdAtMs: 0, cwd: "/tmp/p", id: id, kind: kind, lastActivityMs: at, name: id, rows: 24, state: state, viewers: 0)
  }

  func send(_ request: WireRequest) async throws -> Data {
    switch request.path {
    case "/v1/sessions":
      return try JSONEncoder().encode([
        session("ancienne", at: 10), session("récente", at: 90), session("fini", at: 50),
        session("arrêtée", at: 99, state: .interrupted), session("terminal", at: 99, kind: .shell),
      ])
    case "/v1/live":
      let line = LiveLine(agents: 0, kind: .claude, mood: .done, name: "fini", session: "fini", sinceMs: 50)
      return try JSONEncoder().encode(Live(atMs: 0, lines: [line], more: 0, server: "x", waiting: 0, working: 0))
    default: throw Failure("chat_unavailable")
    }
  }

  func open(_ request: WireRequest) async throws -> any WireSocket { throw Failure.offline }
}

/// « Continuer » écrit à une session que la notification ne désigne que par son nom.
@Suite struct ToldTests {
  private func live(_ lines: (String, String, LiveMood, Int)...) -> Live {
    Live(
      atMs: 0, lines: lines.map { LiveLine(agents: 0, kind: .claude, mood: $0.2, name: $0.1, session: $0.0, sinceMs: $0.3) },
      more: 0, server: "x", waiting: 0, working: 0)
  }

  @Test func theOneThatFinishedWins() {
    let told = live(("a", "Essai", .working, 90), ("b", "Essai", .done, 50)).told("Essai")
    #expect(told?.line.session == "b" && told?.sure == true)
  }

  @Test func twoFinishedUnderTheSameNameStayInDoubt() {
    let told = live(("a", "Essai", .done, 50), ("b", "Essai", .done, 90)).told("Essai")
    #expect(told?.line.session == "b" && told?.sure == false)
  }

  @Test func noneFinishedUnderTheSameNameStaysInDoubt() {
    #expect(live(("a", "Essai", .working, 50), ("b", "Essai", .asking, 90)).told("Essai")?.sure == false)
    #expect(live(("a", "Essai", .working, 50), ("b", "Autre", .done, 90)).told("Essai")?.sure == true)
    #expect(live(("b", "Autre", .done, 90)).told("Essai") == nil)
  }
}
