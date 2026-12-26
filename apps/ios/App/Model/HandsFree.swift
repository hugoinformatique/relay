import AVFoundation
import RelayKit
import UIKit

/// La conversation mains libres d'une session, sans interface : la boucle (`Talk`, dans RelayKit) avec le
/// micro, la voix et la liaison de l'iPhone. Chacun se remplace, et un autre écran peut la reprendre.
@Observable final class HandsFree: Identifiable {
  let talk: Talk
  let session: String
  /// Volume entendu, entre 0 et 1.
  private(set) var level = 0.0

  @ObservationIgnored private let line: SessionLine
  @ObservationIgnored private var notices: [Task<Void, Never>] = []

  init(_ session: Session, store: ServerStore, ear: (any TalkEar)? = nil, mouth: (any TalkMouth)? = nil) {
    self.session = session.id
    let conversation = store.conversation(session.id)
    line = SessionLine(conversation: conversation, store: store)
    let meter = Meter()
    // La démonstration n'ouvre pas le micro. Les essais la rendent aussi muette.
    let isDemo = store.server.isDemo
    let voice: any TalkMouth = mouth ?? (isDemo && UserDefaults.standard.bool(forKey: "handsFreeSilent") ? SilentMouth() : Speaker())
    talk = Talk(ear: ear ?? (isDemo ? DemoEar(store, conversation, meter) : Microphone(store, meter)), mouth: voice, line: line, tool: session.kind.toolName)
    meter.show = { [weak self] in self?.level = $0 }
    talk.changed = { phase in Sound.follow(phase) }
  }

  func start() {
    Floor.shared.take(self) { [weak self] in self?.stop() }
    UIApplication.shared.isIdleTimerDisabled = true
    // Dans une poche, l'écran s'éteint et ne se touche plus.
    UIDevice.current.isProximityMonitoringEnabled = true
    listenToSystem()
    line.open()
    talk.start()
  }

  func stop() {
    talk.stop()
    line.close()
    for notice in notices { notice.cancel() }
    notices = []
    // Arrêtée parce qu'une autre a pris le micro : ces réglages servent à celle-là.
    guard Floor.shared.leave(self) else { return }
    UIApplication.shared.isIdleTimerDisabled = false
    UIDevice.current.isProximityMonitoringEnabled = false
  }

  /// iOS suspend l'app verrouillée ou rangée : la boucle reprend au retour, sans son muet pour l'en empêcher.
  func away() {
    guard Floor.shared.holds(self) else { return }
    talk.away()
    Sound.release()
  }

  func back() { talk.back() }

  private func listenToSystem() {
    guard notices.isEmpty else { return }
    notices = [
      Task { [weak self] in
        for await note in NotificationCenter.default.notifications(named: AVAudioSession.interruptionNotification).map(Self.interruption) {
          // Un appel coupe tout ; raccroché, la boucle reprend.
          if note == .began { self?.talk.away() } else if note == .ended { self?.talk.back() }
        }
      },
      Task { [weak self] in
        for await unplugged in NotificationCenter.default.notifications(named: AVAudioSession.routeChangeNotification).map(Self.isUnplugged) where unplugged {
          self?.talk.pause()
        }
      },
    ]
  }

  private nonisolated static func interruption(_ note: Notification) -> AVAudioSession.InterruptionType? {
    (note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt).flatMap(AVAudioSession.InterruptionType.init)
  }

  private nonisolated static func isUnplugged(_ note: Notification) -> Bool {
    note.userInfo?[AVAudioSessionRouteChangeReasonKey] as? UInt == AVAudioSession.RouteChangeReason.oldDeviceUnavailable.rawValue
  }
}

/// Une seule réserve de son pour écouter et parler, rendue dès que ni l'un ni l'autre ne sert.
private enum Sound {
  private static var isHeld = false

  static func hold() throws {
    let session = AVAudioSession.sharedInstance()
    try session.setCategory(.playAndRecord, mode: .default, options: [.defaultToSpeaker, .allowBluetoothHFP, .allowBluetoothA2DP])
    try session.setActive(true)
    isHeld = true
  }

  static func follow(_ phase: Talk.Phase) {
    switch phase {
    case .starting, .listening, .sending, .speaking: break
    case .off, .waiting, .screen, .paused, .unset, .failed: release()
    }
  }

  /// La musique ou la navigation reprennent.
  static func release() {
    guard isHeld else { return }
    isHeld = false
    try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
  }
}

private final class Meter {
  var show: (Double) -> Void = { _ in }
}

// MARK: Micro

/// L'enregistrement et la transcription de la dictée, avec l'arrêt au silence.
private final class Microphone: TalkEar {
  private let store: ServerStore
  private let meter: Meter
  private let file = URL.temporaryDirectory.appending(path: "mains-libres-\(UUID().uuidString).wav")
  private var recorder: AVAudioRecorder?
  private var isDone = false
  private var isDropped = false

  init(_ store: ServerStore, _ meter: Meter) { (self.store, self.meter) = (store, meter) }

  func prepare() async throws {
    guard await AVAudioApplication.requestRecordPermission() else { throw Failure("mic_denied") }
    try await Dictation.canTranscribe(store)
  }

  func record() async throws -> Bool {
    (isDone, isDropped) = (false, false)
    do {
      try Sound.hold()
      recorder = try Dictation.recorder(to: file, for: 150)
    } catch {
      throw error as? Failure ?? Failure("mic_failed", detail: error.localizedDescription)
    }
    Haptics.tick()
    defer { close() }
    var endpoint = Endpoint()
    var last = ContinuousClock.now
    while let recorder, recorder.isRecording, !isDone, !isDropped {
      try await Task.sleep(for: .milliseconds(60))
      let level = Dictation.loudness(recorder)
      meter.show(level)
      let now = ContinuousClock.now
      let passed = (now - last) / .seconds(1)
      last = now
      switch endpoint.feed(level, after: passed) {
      case .listen: continue
      case .done: return true
      case .nothing: return false
      }
    }
    return !isDropped && endpoint.hasSpoken
  }

  func transcribe() async throws -> String {
    defer { try? FileManager.default.removeItem(at: file) }
    return try await Dictation.text(of: file, store)
  }

  func finish() { isDone = true }

  func cancel() {
    isDropped = true
    // Déjà en transcription : le fichier sert encore.
    guard recorder != nil else { return }
    close()
    try? FileManager.default.removeItem(at: file)
  }

  private func close() {
    recorder?.stop()
    recorder = nil
    meter.show(0)
  }
}

/// Dans la démonstration : une phrase toute faite, et « la première » quand l'agent demande.
private final class DemoEar: TalkEar {
  private let store: ServerStore
  private let conversation: Conversation
  private let meter: Meter
  private var hasSpoken = false
  private var isDone = false
  private var isDropped = false
  private var answer: String?

  init(_ store: ServerStore, _ conversation: Conversation, _ meter: Meter) { (self.store, self.conversation, self.meter) = (store, conversation, meter) }

  func prepare() async throws {}

  func record() async throws -> Bool {
    (isDone, isDropped) = (false, false)
    let isAsked = conversation.chat?.requests.isEmpty == false
    let speaks = isAsked || !hasSpoken
    for step in 0..<40 where !isDone && !isDropped {
      meter.show(speaks && step > 6 ? Double.random(in: 0.2...0.9) : 0.03)
      try await Task.sleep(for: .milliseconds(80))
    }
    meter.show(0)
    answer = isAsked ? "La première" : nil
    return speaks && !isDropped
  }

  func transcribe() async throws -> String {
    if let answer { return answer }
    hasSpoken = true
    return try await Dictation.text(of: URL.temporaryDirectory, store)
  }

  func finish() { isDone = true }
  func cancel() { isDropped = true }
}

// MARK: Voix

private final class Speaker: NSObject, TalkMouth, AVSpeechSynthesizerDelegate {
  private let synthesizer = AVSpeechSynthesizer()
  private var current: (id: ObjectIdentifier, done: CheckedContinuation<Void, Never>)?

  /// La meilleure voix française installée : « premium », puis « améliorée », celle de France d'abord.
  private static let voice = AVSpeechSynthesisVoice.speechVoices()
    .filter { $0.language.hasPrefix("fr") && !$0.voiceTraits.contains(.isNoveltyVoice) && !$0.voiceTraits.contains(.isPersonalVoice) }
    .max { ($0.quality.rawValue, $0.language == "fr-FR" ? 1 : 0) < ($1.quality.rawValue, $1.language == "fr-FR" ? 1 : 0) }
    ?? AVSpeechSynthesisVoice(language: "fr-FR")

  override init() {
    super.init()
    synthesizer.delegate = self
  }

  func say(_ text: String) async {
    hush()
    try? Sound.hold()
    let utterance = AVSpeechUtterance(string: text)
    utterance.voice = Self.voice
    await withCheckedContinuation { done in
      current = (ObjectIdentifier(utterance), done)
      synthesizer.speak(utterance)
    }
  }

  func hush() {
    synthesizer.stopSpeaking(at: .immediate)
    end(current?.id)
  }

  private func end(_ id: ObjectIdentifier?) {
    guard let current, current.id == id else { return }
    self.current = nil
    current.done.resume()
  }

  nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didFinish utterance: AVSpeechUtterance) {
    let id = ObjectIdentifier(utterance)
    Task { @MainActor in end(id) }
  }

  nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didCancel utterance: AVSpeechUtterance) {
    let id = ObjectIdentifier(utterance)
    Task { @MainActor in end(id) }
  }
}

/// Les essais n'ont pas de haut-parleur : la phrase dure le temps qu'on la lirait.
private final class SilentMouth: TalkMouth {
  private var speaking: Task<Void, Never>?

  func say(_ text: String) async {
    speaking = Task { try? await Task.sleep(for: .milliseconds(min(12_000, 3000 + text.count * 45))) }
    await speaking?.value
  }

  func hush() { speaking?.cancel() }
}

// MARK: Liaison

private final class SessionLine: TalkLine {
  private let conversation: Conversation
  private let store: ServerStore
  private var watching: Task<Void, Never>?

  init(conversation: Conversation, store: ServerStore) { (self.conversation, self.store) = (conversation, store) }

  /// Suivie en direct : les événements de l'agent la relisent, la boucle n'a qu'à la regarder.
  func open() {
    guard watching == nil else { return }
    watching = Task { await conversation.watch() }
  }

  func close() {
    guard watching != nil else { return }
    watching = nil
    conversation.leave()
  }

  func read() async throws -> Chat {
    await conversation.read()
    if let failure = conversation.failure { throw failure }
    guard let chat = conversation.chat else { throw Failure.offline }
    return chat
  }

  /// Sans les images jointes au champ : on ne les voit pas en parlant.
  func send(_ text: String) async throws {
    do { try await store.api.say(conversation.session, text) } catch {
      // Ce qui a été dit n'est pas perdu : il attend dans le champ.
      if conversation.draft.isEmpty { conversation.draft = text }
      throw error
    }
  }

  func reply(_ request: String, _ reply: ChatReply) async throws { try await conversation.reply(request, reply) }
}
