import Foundation
import Testing
@testable import RelayKit

private func question(_ labels: [String] = ["9h à 12h", "9h à 13h"], multiple: Bool = false, free: Bool = true, secret: Bool = false, id: String = "q0") -> ChatQuestion {
  ChatQuestion(freeText: free, id: id, multiple: multiple, options: labels.map { QuestionOption(label: $0) }, question: "Quels créneaux proposer ?", secret: secret)
}

private func command(_ subject: String = "npm test") -> RequestContent {
  .approval(.init(choices: [ApprovalChoice(effect: .allowOnce, id: "yes"), ApprovalChoice(effect: .deny, id: "no")],
    tool: ChatTool(action: .command, answers: [], files: [], name: "Bash", outputTruncated: false, state: .running, subject: subject, tasks: [])))
}

private func said(_ order: Int, _ text: String) -> ChatItem { ChatItem(content: .assistant(.init(streaming: false, text: text)), id: "a\(order)", order: order) }
private func asked(_ order: Int, _ text: String) -> ChatItem { ChatItem(content: .user(.init(images: 0, text: text)), id: "u\(order)", order: order) }
private func chat(_ items: [ChatItem] = [], busy: Bool = false, requests: [ChatRequest] = []) -> Chat {
  Chat(agents: [], busy: busy, epoch: "e", full: true, hasEarlier: false, items: items, removed: [], requests: requests, revision: 1, state: .ready)
}

@Suite struct SpokenTests {
  @Test func leavesOutWhatCannotBeHeard() {
    let speech = Spoken.summary("""
      ## C'est prêt

      J'ai modifié `src/components/booking/Reservation.astro` et [la doc](https://example.com/a/b). Voici la commande :

      ```sh
      npm run secret-build
      ```

      | Fichier | Lignes |
      |---|---|
      | tableau.ts | 12 |

      Les **5 tests** passent 🎉. Voir https://example.com/pull/12.
      """)
    #expect(speech.text == "C'est prêt. J'ai modifié Reservation.astro et la doc. Voici la commande. Les 5 tests passent. Voir un lien.")
    #expect(speech.rest.isEmpty)
  }

  @Test func announcesALongListInsteadOfReadingIt() {
    let speech = Spoken.summary((1...9).map { "- point \($0)" }.joined(separator: "\n"))
    #expect(speech.text == "point 1. point 2. point 3. Et 6 autres points à l’écran.")
  }

  @Test func keepsTheStartAndTheFinalQuestion() {
    let body = (1...20).map { "Voici la phrase numéro \($0) du compte rendu." }.joined(separator: " ")
    let speech = Spoken.summary("\(body) Voulez-vous que je publie ?")
    #expect(speech.text.count <= Spoken.limit)
    #expect(speech.text.hasPrefix("Voici la phrase numéro 1 du compte rendu."))
    #expect(speech.text.hasSuffix("compte rendu. Voulez-vous que je publie ?"))
    // La suite reprend là où le début s'est arrêté, sans la question déjà dite.
    let next = Spoken.cut(speech.rest)
    let read = speech.text.components(separatedBy: "Voici").count - 1
    #expect(next.text.hasPrefix("Voici la phrase numéro \(read + 1) "))
    #expect(!speech.rest.joined().contains("publie"))
  }

  @Test func cutsAnEndlessSentenceBetweenWords() {
    let speech = Spoken.summary(String(repeating: "mot ", count: 200))
    #expect(speech.text.count <= Spoken.limit)
    #expect(speech.text.hasSuffix("mot"))
    #expect(speech.rest.first?.hasPrefix("mot") == true)
  }

  @Test func saysSoWhenEverythingIsOnScreen() {
    #expect(Spoken.summary("```\nls\n```").text == "La réponse est à lire à l’écran.")
  }

  @Test func numbersTheChoices() {
    let spoken = Spoken.question(question(), at: 0, of: 2)
    #expect(spoken.hasPrefix("Question 1 sur 2. Quels créneaux proposer ?"))
    #expect(spoken.contains("1 : 9h à 12h.\n2 : 9h à 13h."))
  }

  @Test(arguments: [
    ("2", ["9h à 13h"]), ("La deuxième.", ["9h à 13h"]), ("numéro un", ["9h à 12h"]), ("Oui, la dernière", ["9h à 13h"]),
    ("9 h à 12 h", ["9h à 12h"]), ("plutôt de 9h à 13h", ["9h à 13h"]),
    ("Pas le samedi", ["Pas le samedi"]), ("Ajoute une option à midi", ["Ajoute une option à midi"]),
  ])
  func understandsAnAnswer(heard: String, answer: [String]) { #expect(Spoken.answer(heard, to: question()) == answer) }

  @Test func asksAgainRatherThanGuessing() {
    #expect(Spoken.answer("la septième", to: question()) == nil)
    #expect(Spoken.answer("peut-être", to: question(free: false)) == nil)
    #expect(Spoken.answer("...", to: question()) == nil)
    // « Pas le matin » ne vaut pas « Matin ».
    #expect(Spoken.answer("pas le matin", to: question(["Matin", "Soir"], free: false)) == nil)
  }

  @Test func takesSeveralChoices() {
    let several = question(["Révision", "Freins", "Pneus"], multiple: true, free: false)
    #expect(Spoken.answer("la première et la troisième", to: several) == ["Révision", "Pneus"])
    #expect(Spoken.answer("freins, pneus", to: several) == ["Freins", "Pneus"])
    #expect(Spoken.answer("freins et autre chose", to: several) == nil)
  }

  @Test func hearsStopOnlyOnItsOwn() {
    #expect(Spoken.isStop("Arrête.") && Spoken.isStop("Stop !"))
    #expect(!Spoken.isStop("Arrête le serveur de test"))
  }

  @Test func aPermissionIsOneSentenceSentToTheScreen() {
    #expect(Spoken.permission(command(), tool: "Claude Code") == "Claude Code demande à lancer la commande npm test, à décider à l’écran.")
    #expect(Spoken.permission(command(String(repeating: "x y ", count: 30)), tool: "Codex") == "Codex demande à lancer une commande, à décider à l’écran.")
  }

  @Test func siriSaysTheReplyOrThatSomethingWaits() {
    let done = chat([asked(1, "Fais"), said(2, "Voilà.")])
    #expect(Spoken.news(done, name: "Tarifs", tool: "Codex") == "Tarifs. Voilà.")
    #expect(Spoken.news(chat([said(1, "Avant."), asked(2, "Fais")]), name: "Tarifs", tool: "Codex") == "Tarifs n’a pas encore répondu.")
    let waits = chat([said(1, "Avant.")], busy: true, requests: [ChatRequest(atMs: 0, content: command(), id: "r")])
    #expect(Spoken.news(waits, name: "Tarifs", tool: "Codex").hasPrefix("Tarifs vous attend. Codex demande à lancer"))
  }

  @Test func siriPicksTheLastActiveConversation() {
    func session(_ id: String, _ at: Int, kind: SessionKind = .claude, state: SessionState = .running, waiting: Bool = false) -> Session {
      Session(cols: 80, createdAtMs: 1, cwd: "/a", id: id, kind: kind, lastActivityMs: at, name: "n", rows: 24, state: state, viewers: 0, waiting: waiting)
    }
    let all = [session("a", 10, waiting: true), session("b", 30), session("shell", 90, kind: .shell), session("off", 99, state: .interrupted)]
    #expect(Spoken.latest(all)?.id == "b")
    #expect(Spoken.latest(all, waitingFirst: true)?.id == "a")
  }
}

@Suite struct EndpointTests {
  private func run(_ levels: [(Double, Double)]) -> (Endpoint.Verdict, Double) {
    var endpoint = Endpoint()
    var time = 0.0
    for (level, seconds) in levels {
      for _ in 0..<Int((seconds / 0.1).rounded()) {
        time += 0.1
        let verdict = endpoint.feed(level, after: 0.1)
        if verdict != .listen { return (verdict, time) }
      }
    }
    return (.listen, time)
  }

  @Test func stopsAfterTheSilenceThatFollowsSpeech() {
    let (verdict, time) = run([(0.02, 1), (0.6, 2), (0.02, 1), (0.6, 1), (0.02, 5)])
    #expect(verdict == .done)
    #expect(abs(time - (5 + Endpoint.silence)) < 0.25)
  }

  @Test func sendsNothingWhenNothingWasSaid() {
    #expect(run([(0.02, 20)]).0 == .nothing)
    // Un choc bref n'est pas une phrase.
    #expect(run([(0.02, 1), (0.9, 0.1), (0.02, 20)]).0 == .nothing)
  }

  @Test func hearsTheEndOverRoadNoise() {
    #expect(run([(0.3, 1), (0.8, 2), (0.32, 3)]).0 == .done)
  }
}

// MARK: Boucle

@MainActor private final class Ear: TalkEar {
  /// Ce qui sera dit, tour après tour. `nil` : silence. Épuisé, le micro reste ouvert.
  var script: [String?]
  var failure: Failure?
  private(set) var listened = 0
  private var current = ""
  private var open: CheckedContinuation<Bool, Never>?
  init(_ script: [String?]) { self.script = script }

  func prepare() async throws { if let failure { throw failure } }
  func record() async throws -> Bool {
    listened += 1
    guard !script.isEmpty else { return await withCheckedContinuation { open = $0 } }
    guard let next = script.removeFirst() else { return false }
    current = next
    return true
  }
  func transcribe() async throws -> String { current }
  func finish() { end(false) }
  func cancel() { end(false) }
  private func end(_ spoke: Bool) {
    open?.resume(returning: spoke)
    open = nil
  }
}

@MainActor private final class Mouth: TalkMouth {
  private(set) var spoken: [String] = []
  /// Faux : la phrase dure jusqu'à `hush`.
  var isQuick = true
  private var open: CheckedContinuation<Void, Never>?

  func say(_ text: String) async {
    spoken.append(text)
    if !isQuick { await withCheckedContinuation { open = $0 } }
  }
  func hush() {
    open?.resume()
    open = nil
  }
}

@MainActor private final class Desk: TalkLine {
  var now: Chat
  private(set) var sent: [String] = []
  private(set) var replies: [ChatReply] = []
  /// Ce que l'agent répond à un envoi.
  var answer = "C’est fait."
  init(_ now: Chat = chat()) { self.now = now }

  func read() async throws -> Chat { now }
  func send(_ text: String) async throws {
    sent.append(text)
    let order = (now.items.last?.order ?? 0) + 1
    now.items += [asked(order, text), said(order + 1, answer)]
  }
  func reply(_ request: String, _ reply: ChatReply) async throws {
    replies.append(reply)
    now.requests = []
    now.items.append(said((now.items.last?.order ?? 0) + 1, "Je continue."))
    now.busy = false
  }
}

@MainActor @Suite struct TalkTests {
  private func make(_ ear: Ear, _ mouth: Mouth, _ desk: Desk) -> Talk {
    Talk(ear: ear, mouth: mouth, line: desk, tool: "Claude Code", pace: .milliseconds(1))
  }

  private func until(_ condition: () -> Bool, _ what: String, at location: SourceLocation = #_sourceLocation) async {
    for _ in 0..<2000 where !condition() { try? await Task.sleep(for: .milliseconds(1)) }
    #expect(condition(), "\(what)", sourceLocation: location)
  }

  @Test func oneTurnListensSendsReadsAndListensAgain() async {
    let (ear, mouth, desk) = (Ear(["Ajoute les horaires"]), Mouth(), Desk(chat([said(1, "Ancienne réponse.")])))
    let talk = make(ear, mouth, desk)
    talk.start()
    await until({ ear.listened == 2 }, "nouvelle écoute")
    #expect(desk.sent == ["Ajoute les horaires"])
    #expect(mouth.spoken == ["C’est fait."])
    #expect(talk.phase == .listening)
    talk.stop()
    #expect(talk.phase == .off)
  }

  @Test func sendsNothingAfterSilencesAndPauses() async {
    let (ear, mouth, desk) = (Ear([nil, "  ", nil, nil, nil]), Mouth(), Desk())
    let talk = make(ear, mouth, desk)
    talk.start()
    await until({ talk.phase == .paused }, "en pause")
    #expect(ear.listened == Talk.patience)
    #expect(desk.sent.isEmpty && mouth.spoken.isEmpty)
    talk.tap()
    // Encore deux silences : le compte est reparti de zéro.
    await until({ ear.listened == Talk.patience + 3 }, "reprend au toucher")
    talk.stop()
  }

  @Test func stopLeavesWithoutSending() async {
    let (ear, desk) = (Ear(["Arrête."]), Desk())
    let talk = make(ear, Mouth(), desk)
    talk.start()
    await until({ talk.phase == .off }, "quitte")
    #expect(desk.sent.isEmpty)
  }

  @Test func touchingCutsTheReadingAndListens() async {
    let (ear, mouth, desk) = (Ear(["Bonjour"]), Mouth(), Desk())
    mouth.isQuick = false
    let talk = make(ear, mouth, desk)
    talk.start()
    await until({ talk.phase == .speaking }, "parle")
    #expect(ear.listened == 1)
    talk.tap()
    await until({ talk.phase == .listening && ear.listened == 2 }, "écoute")
    #expect(mouth.spoken.count == 1)
    talk.stop()
  }

  @Test func aCallReplaysWhatWasCut() async {
    let (ear, mouth, desk) = (Ear(["Bonjour"]), Mouth(), Desk())
    mouth.isQuick = false
    let talk = make(ear, mouth, desk)
    talk.start()
    await until({ talk.phase == .speaking }, "parle")
    talk.away()
    try? await Task.sleep(for: .milliseconds(20))
    #expect(mouth.spoken.count == 1 && ear.listened == 1)
    talk.back()
    await until({ mouth.spoken.count == 2 }, "redit au retour")
    talk.stop()
  }

  @Test func answersAQuestionByVoice() async {
    let request = ChatRequest(atMs: 0, content: .questions(.init(questions: [question(), question(["Oui", "Non"], free: false, id: "q1")])), id: "r")
    let (ear, mouth, desk) = (Ear(["la deuxième", "peut-être", "non"]), Mouth(), Desk(chat(busy: true, requests: [request])))
    let talk = make(ear, mouth, desk)
    talk.start()
    await until({ ear.listened == 4 }, "réponse donnée, réécoute")
    #expect(desk.replies == [.answers(.init(answers: ["q0": ["9h à 13h"], "q1": ["Non"]]))])
    // La deuxième question a été redite après une réponse incomprise.
    #expect(mouth.spoken.count { $0.hasPrefix("Question 2 sur 2") } == 2)
    #expect(mouth.spoken.last == "Je continue.")
    talk.stop()
  }

  /// La règle qui compte : quoi qu'on dise, la voix n'autorise rien.
  @Test(arguments: [
    command(), .plan(.init(choices: [ApprovalChoice(effect: .acceptEdits, id: "yes")], plan: "Tout refaire")),
    .folder(.init(choices: [ApprovalChoice(effect: .allowAlways, id: "yes")], path: "/home/demo/x")),
  ])
  func neverAllowsByVoice(content: RequestContent) async {
    let request = ChatRequest(atMs: 0, content: content, id: "r")
    let (ear, mouth, desk) = (Ear(["oui autorise", "1", "oui"]), Mouth(), Desk(chat(busy: true, requests: [request])))
    let talk = make(ear, mouth, desk)
    talk.start()
    await until({ talk.phase == .screen(request) }, "attend le doigt")
    try? await Task.sleep(for: .milliseconds(30))
    talk.tap()
    #expect(talk.phase == .screen(request))
    #expect(ear.listened == 0 && desk.replies.isEmpty && desk.sent.isEmpty)
    #expect(mouth.spoken.count == 1)
    // Réglée à l'écran : la boucle repart.
    desk.now = chat([said(3, "C’est appliqué.")])
    await until({ mouth.spoken.last == "C’est appliqué." }, "reprend")
    talk.stop()
  }

  @Test func givesAnIncomprehensibleQuestionToTheScreen() async {
    let request = ChatRequest(atMs: 0, content: .questions(.init(questions: [question(free: false)])), id: "r")
    let (ear, desk) = (Ear([nil, "euh", "je ne sais pas"]), Desk(chat(busy: true, requests: [request])))
    let talk = make(ear, Mouth(), desk)
    talk.start()
    await until({ talk.phase == .screen(request) }, "à l'écran")
    #expect(desk.replies.isEmpty)
    talk.stop()
  }

  @Test func offersTheRestOfALongReply() async {
    let desk = Desk()
    desk.answer = (1...20).map { "Voici la phrase numéro \($0) du compte rendu." }.joined(separator: " ")
    let (ear, mouth) = (Ear(["Résume", "la suite"]), Mouth())
    let talk = make(ear, mouth, desk)
    talk.start()
    await until({ ear.listened == 3 }, "après la suite")
    #expect(desk.sent == ["Résume"])
    #expect(mouth.spoken.count == 2 && mouth.spoken[0].hasSuffix("pour la suite."))
    #expect(!mouth.spoken[1].contains("numéro 1 "))
    talk.stop()
  }

  @Test func saysHowToFixDictationInsteadOfFailing() async {
    let ear = Ear([])
    ear.failure = Failure("speech_unavailable")
    let talk = make(ear, Mouth(), Desk())
    talk.start()
    await until({ talk.phase == .unset(Failure("speech_unavailable")) }, "à régler")
    #expect(ear.listened == 0)
  }
}
