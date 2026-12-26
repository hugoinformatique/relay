import Foundation
import Observation

/// Le micro : prêt, puis une phrase à la fois.
@MainActor public protocol TalkEar: AnyObject {
  /// Micro et transcription disponibles, sinon l'échec qui dit quoi régler.
  func prepare() async throws
  /// Écoute jusqu'à la fin de la phrase. Faux : rien n'a été dit, rien n'est à transcrire.
  func record() async throws -> Bool
  func transcribe() async throws -> String
  /// La personne a fini : garder ce qui est dit.
  func finish()
  /// Abandonner l'écoute.
  func cancel()
}

/// La voix. `say` rend la main quand la phrase est dite, ou coupée par `hush`.
@MainActor public protocol TalkMouth: AnyObject {
  func say(_ text: String) async
  func hush()
}

/// La session à qui l'on parle.
@MainActor public protocol TalkLine: AnyObject {
  func read() async throws -> Chat
  func send(_ text: String) async throws
  func reply(_ request: String, _ reply: ChatReply) async throws
}

/// La conversation mains libres, sans interface : écouter, envoyer, attendre, lire, réécouter. L'iPhone la
/// montre aujourd'hui, un autre écran pourra la reprendre.
///
/// Elle ne répond qu'aux questions. Une autorisation est lue, puis attend le doigt : une voix mal comprise
/// ne doit jamais autoriser une commande.
@MainActor @Observable public final class Talk {
  public enum Phase: Hashable, Sendable {
    case off, starting, listening, sending, waiting, speaking
    /// Une demande attend sur l'écran.
    case screen(ChatRequest)
    case paused
    /// La transcription n'est pas réglée, ou refusée : l'écran mène au réglage.
    case unset(Failure)
    case failed(Failure)
  }

  public struct Line: Hashable, Sendable {
    public var isMine: Bool
    public var text: String
  }

  public private(set) var phase = Phase.off
  /// Le dernier texte entendu ou dit.
  public private(set) var last: Line?

  /// Silences de suite avant de se mettre en pause.
  public static let patience = 3
  /// Lectures sans travail ni réponse avant de renoncer à attendre.
  private static let lost = 30

  @ObservationIgnored private let ear: any TalkEar
  @ObservationIgnored private let mouth: any TalkMouth
  @ObservationIgnored private let line: any TalkLine
  @ObservationIgnored private let tool: String
  @ObservationIgnored private let pace: Duration
  /// Appelé à chaque changement d'étape : le son se libère quand il ne sert plus.
  @ObservationIgnored public var changed: (Phase) -> Void = { _ in }

  @ObservationIgnored private var task: Task<Void, Never>?
  @ObservationIgnored private var isAway = false
  @ObservationIgnored private var isPaused = false
  /// Compte les interruptions : ce qui écoutait ou parlait alors est à refaire.
  @ObservationIgnored private var breaks = 0
  @ObservationIgnored private var sleepers: [CheckedContinuation<Void, Never>] = []
  @ObservationIgnored private var silences = 0
  @ObservationIgnored private var rest: [String] = []

  public init(ear: any TalkEar, mouth: any TalkMouth, line: any TalkLine, tool: String, pace: Duration = .seconds(1)) {
    (self.ear, self.mouth, self.line, self.tool, self.pace) = (ear, mouth, line, tool, pace)
  }

  // MARK: Commandes

  public func start() {
    stop()
    (silences, rest, last, isPaused, isAway) = (0, [], nil, false, false)
    move(.starting)
    task = Task { await run() }
  }

  public func stop() {
    task?.cancel()
    task = nil
    ear.cancel()
    mouth.hush()
    wake()
    move(.off)
  }

  /// Le geste sur le grand repère : finir sa phrase, couper la parole, reprendre.
  public func tap() {
    switch phase {
    case .listening: ear.finish()
    case .speaking: mouth.hush()
    case .paused:
      (isPaused, silences) = (false, 0)
      wake()
    case .unset, .failed: start()
    case .off, .starting, .sending, .waiting, .screen: break
    }
  }

  /// Écouteurs retirés : ne pas continuer à voix haute.
  public func pause() {
    guard task != nil, !isPaused else { return }
    isPaused = true
    cut()
    if phase == .listening || phase == .speaking { move(.paused) }
  }

  /// App en arrière-plan, appel : iOS reprend le micro. On recommence au retour.
  public func away() {
    guard task != nil, !isAway else { return }
    isAway = true
    cut()
  }

  public func back() {
    guard isAway else { return }
    isAway = false
    wake()
  }

  private func cut() {
    breaks += 1
    ear.cancel()
    mouth.hush()
  }

  private func wake() {
    let waiting = sleepers
    sleepers = []
    for sleeper in waiting { sleeper.resume() }
  }

  private func move(_ next: Phase) {
    guard next != phase else { return }
    phase = next
    changed(next)
  }

  // MARK: Boucle

  private struct Stopped: Error {}

  private func show(_ next: Phase) throws {
    try Task.checkCancellation()
    move(next)
  }

  /// Attend que l'on soit là, et pas en pause.
  private func present() async throws {
    while isAway || isPaused {
      if isPaused { try show(.paused) }
      // Arrêtée avant de s'endormir, personne ne la réveillerait.
      try Task.checkCancellation()
      await withCheckedContinuation { sleepers.append($0) }
      try Task.checkCancellation()
    }
  }

  private func run() async {
    do {
      try await ear.prepare()
      let chat = try await read()
      // Entrer pendant qu'il travaille ou qu'il demande : commencer par là.
      if chat.busy || !chat.requests.isEmpty { try await follow(after: chat.lastUserOrder, sent: false) }
      while true {
        guard let heard = try await hear() else {
          silences += 1
          if silences >= Self.patience { isPaused = true }
          continue
        }
        silences = 0
        if !rest.isEmpty, Spoken.isMore(heard) {
          try await tell(Spoken.cut(rest))
          continue
        }
        rest = []
        try show(.sending)
        let before = try await read()
        // Une demande est arrivée entre-temps : elle passe d'abord.
        if before.requests.isEmpty {
          try await line.send(heard)
          try await follow(after: before.items.last?.order ?? -1, sent: true)
        } else {
          try await follow(after: before.lastUserOrder, sent: false)
        }
      }
    } catch is Stopped {
      stop()
    } catch {
      guard !Task.isCancelled, !(error is CancellationError) else { return }
      let failure = error as? Failure ?? Failure("offline", detail: error.localizedDescription)
      move(["speech_unavailable", "speech_denied", "mic_denied", "voice_not_set", "voice_key_missing", "voice_key_refused"].contains(failure.code) ? .unset(failure) : .failed(failure))
    }
  }

  /// Une phrase de la personne, ou `nil` pour un silence. « Stop » quitte d'où que l'on soit.
  private func hear() async throws -> String? {
    while true {
      try await present()
      let before = breaks
      try show(.listening)
      let spoke = try await ear.record()
      try Task.checkCancellation()
      if before != breaks { continue }
      guard spoke else { return nil }
      try show(.sending)
      let text = try await ear.transcribe().trimmingCharacters(in: .whitespacesAndNewlines)
      try Task.checkCancellation()
      guard !text.isEmpty else { return nil }
      last = Line(isMine: true, text: text)
      if Spoken.isStop(text) { throw Stopped() }
      return text
    }
  }

  private func say(_ text: String) async throws {
    while true {
      try await present()
      let before = breaks
      last = Line(isMine: false, text: text)
      try show(.speaking)
      await mouth.say(text)
      try Task.checkCancellation()
      // Interrompue par un appel ou un départ : à redire.
      if before == breaks { return }
    }
  }

  private func tell(_ speech: Spoken.Speech) async throws {
    rest = speech.rest
    try await say(speech.rest.isEmpty ? speech.text : "\(speech.text)\nDites « suite » pour la suite.")
  }

  /// Quelques échecs de suite passent : au retour de l'arrière-plan, la liaison met un instant à revenir.
  private func read() async throws -> Chat {
    var missed = 0
    while true {
      do { return try await line.read() } catch {
        missed += 1
        if missed > 4 || error is CancellationError { throw error }
        try await Task.sleep(for: pace)
      }
    }
  }

  /// Suit le travail jusqu'à sa réponse, demandes comprises.
  private func follow(after order: Int, sent: Bool) async throws {
    var (order, sent, quiet) = (order, sent, 0)
    while true {
      try await present()
      let chat = try await read()
      try Task.checkCancellation()
      if let request = chat.requests.first {
        try await handle(request)
        (order, sent, quiet) = (chat.items.last?.order ?? order, false, 0)
        continue
      }
      try show(.waiting)
      // Après un envoi, la réponse suit notre message : la fin du travail précédent ne compte pas.
      let mine = chat.items.last { if case .user = $0.content { $0.order > order } else { false } }?.order
      quiet = chat.busy ? 0 : quiet + 1
      if quiet >= 2 {
        if let reply = chat.reply(after: sent ? mine ?? .max : order) { return try await tell(Spoken.summary(reply)) }
        if let trouble = chat.trouble(after: order) { return try await say(trouble) }
        if quiet >= Self.lost {
          if let reply = chat.reply(after: order) { return try await tell(Spoken.summary(reply)) }
          return try await say("Pas de réponse pour l’instant.")
        }
      }
      try await Task.sleep(for: pace)
    }
  }

  private func isPending(_ request: ChatRequest) async throws -> Bool {
    try await read().requests.contains { $0.id == request.id }
  }

  private func handle(_ request: ChatRequest) async throws {
    guard case .questions(let body) = request.content, !body.questions.contains(where: \.secret) else {
      try await say(Spoken.permission(request.content, tool: tool))
      return try await onScreen(request)
    }
    var answers: [String: [String]] = [:]
    for (index, question) in body.questions.enumerated() {
      var tries = 0
      while answers[question.id] == nil {
        try await say(Spoken.question(question, at: index, of: body.questions.count))
        // Réglée ailleurs pendant la lecture.
        guard try await isPending(request) else { return }
        if let heard = try await hear() { answers[question.id] = Spoken.answer(heard, to: question) }
        tries += 1
        if answers[question.id] == nil, tries >= Self.patience { return try await onScreen(request) }
      }
    }
    guard try await isPending(request) else { return }
    try show(.sending)
    do { try await line.reply(request.id, .answers(.init(answers: answers))) } catch let failure as Failure where failure.code == "request_closed" {}
  }

  /// Le micro reste fermé tant que l'écran n'a pas répondu.
  private func onScreen(_ request: ChatRequest) async throws {
    while try await isPending(request) {
      try show(.screen(request))
      try await Task.sleep(for: pace)
    }
  }
}

extension Chat {
  fileprivate func trouble(after order: Int) -> String? {
    for item in items.reversed() where item.order > order {
      guard case .notice(let notice) = item.content else { continue }
      if notice.kind == .error { return "L’outil a signalé une erreur." }
      if notice.kind == .interrupted { return "Le travail a été arrêté." }
    }
    return state == .closed ? "L’outil est fermé dans cette session." : nil
  }
}
