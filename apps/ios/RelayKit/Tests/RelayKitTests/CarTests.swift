import Testing
@testable import RelayKit

private func session(_ id: String, at: Int, kind: SessionKind = .claude, state: SessionState = .running, waiting: Bool = false, working: Bool? = nil) -> Session {
  Session(cols: 80, createdAtMs: 0, cwd: "/home/demo/atelier", id: id, kind: kind, lastActivityMs: at, name: id, rows: 24, state: state, viewers: 0, waiting: waiting, working: working)
}

private func list(_ sessions: [Session]?, locked: Bool = false, hasServer: Bool = true, failure: Failure? = nil) -> Car.List {
  Car.list(locked: locked, hasServer: hasServer, sessions: sessions, failure: failure)
}

private func lines(_ list: Car.List) -> [Car.Line] { if case .conversations(let lines) = list { lines } else { [] } }

@Suite struct CarTests {
  @Test func putsTheWaitingFirstThenTheLatest() {
    let shown = lines(list([
      session("ancienne", at: 1), session("récente", at: 9, working: true), session("attend", at: 2, waiting: true),
      session("terminal", at: 20, kind: .shell), session("interrompue", at: 30, state: .interrupted),
    ]))
    #expect(shown.map(\.id) == ["attend", "récente", "ancienne"])
    #expect(shown.map(\.detail) == ["Vous attend", "Au travail", "atelier"])
  }

  @Test func staysShort() {
    #expect(lines(list((1...20).map { session("s\($0)", at: $0) })).count == Car.most)
  }

  @Test func showsNothingBehindFaceID() {
    let shown = list([session("secret", at: 1)], locked: true)
    #expect(lines(shown).isEmpty)
    #expect(shown == .notice(Car.Notice("Relay est verrouillé par Face ID", "Rien n’est disponible en voiture")))
  }

  @Test func saysWhyThereIsNothingToChoose() {
    let title = { (list: Car.List) in if case .notice(let notice) = list { notice.title } else { "" } }
    #expect(title(list(nil, hasServer: false)) == "Aucun serveur relié")
    #expect(title(list(nil)) == "Chargement")
    #expect(title(list([session("terminal", at: 1, kind: .shell)])) == "Aucune conversation ouverte")
    // La liste d'avant la coupure ne se choisit plus.
    #expect(title(list([session("a", at: 1)], failure: .offline)) == "Le serveur ne répond pas")
  }

  @Test func offersNoAnswerToARequest() {
    let request = ChatRequest(atMs: 0, content: .folder(.init(choices: [], path: "/tmp/x")), id: "r")
    #expect(Car.step(.screen(request)) == .show(.decide))
    #expect(Car.State.decide.action == nil)
  }

  @Test func followsTheConversation() {
    #expect(Car.step(.starting) == .opening)
    #expect(Car.step(.sending) == .show(.working))
    #expect(Car.step(.off) == .over)
    #expect(Car.step(.unset(Failure("mic_denied"))) == .trouble(Car.Notice("Relay n’a pas accès au micro", "À régler sur l’iPhone, à l’arrêt")))
    // La limite de CarPlay : au-delà, le gabarit lève une exception.
    #expect(Car.State.allCases.count <= 5)
  }
}

@MainActor @Suite struct FloorTests {
  private final class Owner {}

  @Test func givesTheMicrophoneToTheLastOne() {
    let floor = Floor()
    let (phone, car) = (Owner(), Owner())
    var stopped: [String] = []
    floor.take(phone) { stopped.append("iPhone") }
    floor.take(car) { stopped.append("voiture") }
    #expect(stopped == ["iPhone"])
    #expect(floor.holds(car))
    // L'écran de l'iPhone qui se ferme ensuite ne reprend rien à la voiture.
    #expect(!floor.leave(phone))
    #expect(floor.holds(car))
    // Reprendre la sienne ne l'arrête pas.
    floor.take(car) { stopped.append("voiture") }
    #expect(stopped == ["iPhone"])
  }
}
