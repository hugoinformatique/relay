import AVFoundation
import RelayKit
import Speech
import Synchronization

/// Du micro au texte. Le service choisi sur le serveur transcrit ; sans lui, l'iPhone le fait seul, sans rien envoyer.
@Observable final class Dictation {
  enum Step: Equatable {
    case idle
    case asking
    case recording(since: Date)
    case writing
    /// L'enregistrement est gardé : réessayer ne demande pas de tout redire.
    case failed
  }

  private(set) var step = Step.idle
  /// Volume entre 0 et 1, le plus récent à la fin.
  private(set) var levels: [Double] = []
  /// Le micro est ouvert, mais n'entend rien depuis un moment.
  private(set) var isSilent = false
  var isActive: Bool { step != .idle }

  /// L'agent accepte six minutes. S'arrêter avant évite de perdre un long message.
  private static let longest: TimeInterval = 5 * 60
  private static let shown = 60

  @ObservationIgnored private var recorder: AVAudioRecorder?
  @ObservationIgnored private var listening: Task<Void, Never>?
  @ObservationIgnored private var work: Task<Void, Never>?
  private let file = URL.temporaryDirectory.appending(path: "dictee-\(UUID().uuidString).wav")

  func start(_ store: ServerStore, write: @escaping (String) -> Void) {
    guard !isActive else { return }
    step = .asking
    work = Task {
      let opened: Void? = await AppModel.shared.attempt {
        if !store.server.isDemo {
          guard await AVAudioApplication.requestRecordPermission() else { throw Failure("mic_denied") }
          try Task.checkCancellation()
          try open()
        }
      }
      guard step == .asking else { return }
      guard opened != nil else { return step = .idle }
      Haptics.tick()
      step = .recording(since: .now)
      listen(store, write)
    }
  }

  func finish(_ store: ServerStore, write: @escaping (String) -> Void) {
    guard case .recording = step else { return }
    close()
    transcribe(store, write: write)
  }

  func transcribe(_ store: ServerStore, write: @escaping (String) -> Void) {
    step = .writing
    work = Task {
      let text = await AppModel.shared.attempt { try await Self.text(of: file, store) }
      guard !Task.isCancelled else { return }
      guard let text else { return step = .failed }
      forget()
      guard !text.isEmpty else {
        await AppModel.shared.attempt { throw Failure("nothing_heard") }
        return
      }
      Haptics.drop()
      write(text)
    }
  }

  func cancel() {
    work?.cancel()
    close()
    forget()
  }

  // MARK: Micro

  private func open() throws {
    let session = AVAudioSession.sharedInstance()
    do {
      try session.setCategory(.record, mode: .default)
      try session.setActive(true)
      recorder = try Self.recorder(to: file, for: Self.longest)
    } catch {
      close()
      throw error as? Failure ?? Failure("mic_failed", detail: error.localizedDescription)
    }
  }

  private func listen(_ store: ServerStore, _ write: @escaping (String) -> Void) {
    levels = []
    isSilent = false
    listening = Task {
      var heard = Date.now
      while !Task.isCancelled {
        // Un appel, une autre app ou la durée maximale arrête le micro : ce qui est dit n'est pas perdu.
        if let recorder, !recorder.isRecording { return finish(store, write: write) }
        let loud = level(store.server.isDemo)
        levels = Array((levels + [loud]).suffix(Self.shown))
        if loud > 0.12 { heard = .now }
        isSilent = Date.now.timeIntervalSince(heard) > 4
        try? await Task.sleep(for: .milliseconds(60))
      }
    }
  }

  private func level(_ isDemo: Bool) -> Double {
    if isDemo { return Double.random(in: 0.1...0.9) * abs(sin(Date.now.timeIntervalSinceReferenceDate * 2)) }
    return recorder.map(Self.loudness) ?? 0
  }

  // MARK: Partagé avec les mains libres

  /// Un micro déjà ouvert. La session audio est à préparer avant.
  static func recorder(to file: URL, for longest: TimeInterval) throws -> AVAudioRecorder {
    // Ce que tous les services de transcription savent lire.
    let recorder = try AVAudioRecorder(url: file, settings: [
      AVFormatIDKey: Int(kAudioFormatLinearPCM), AVSampleRateKey: 16_000, AVNumberOfChannelsKey: 1,
      AVLinearPCMBitDepthKey: 16, AVLinearPCMIsFloatKey: false, AVLinearPCMIsBigEndianKey: false,
    ])
    recorder.isMeteringEnabled = true
    guard recorder.record(forDuration: longest) else { throw Failure("mic_failed") }
    return recorder
  }

  static func loudness(_ recorder: AVAudioRecorder) -> Double {
    recorder.updateMeters()
    // Une voix posée tient entre -50 et -15 décibels.
    return min(1, max(0, (Double(recorder.averagePower(forChannel: 0)) + 50) / 35))
  }

  /// La demande au service choisi sur le serveur, sinon à l'iPhone seul.
  static func text(of file: URL, _ store: ServerStore) async throws -> String {
    if store.server.isDemo { return try await store.api.transcript(of: Data()) }
    guard try await service(store) != nil else { return try await OnDevice.transcribe(file) }
    return try await store.api.transcript(of: Data(contentsOf: file))
  }

  /// Sans service sur le serveur, dire tout de suite si l'iPhone ne peut pas transcrire seul.
  static func canTranscribe(_ store: ServerStore) async throws {
    if try await service(store) == nil { try await OnDevice.check() }
  }

  private static func service(_ store: ServerStore) async throws -> Voice? {
    do { return try await store.api.voice().voice } catch let failure as Failure where failure.code == "route_not_found" { return nil }
  }

  private func close() {
    listening?.cancel()
    listening = nil
    guard let recorder else { return }
    recorder.stop()
    self.recorder = nil
    // Rend le son à l'app qui jouait de la musique.
    try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
  }

  private func forget() {
    try? FileManager.default.removeItem(at: file)
    levels = []
    step = .idle
  }
}

/// La reconnaissance d'Apple, sur l'appareil seulement : la voix ne part pas chez elle.
private nonisolated enum OnDevice {
  @discardableResult static func check() async throws -> SFSpeechRecognizer {
    let status = await withCheckedContinuation { answer in SFSpeechRecognizer.requestAuthorization { answer.resume(returning: $0) } }
    guard status == .authorized else { throw Failure("speech_denied") }
    guard let recognizer = SFSpeechRecognizer(), recognizer.isAvailable, recognizer.supportsOnDeviceRecognition else { throw Failure("speech_unavailable") }
    return recognizer
  }

  static func transcribe(_ file: URL) async throws -> String {
    let recognizer = try await check()
    let request = SFSpeechURLRecognitionRequest(url: file)
    request.requiresOnDeviceRecognition = true
    request.shouldReportPartialResults = false
    request.addsPunctuation = true
    request.contextualStrings = ["Claude Code", "Codex", "commit", "worktree", "pull request", "API", "branche"]
    let once = Once()
    let said: String = try await withCheckedThrowingContinuation { answer in
      recognizer.recognitionTask(with: request) { result, error in
        if let result, result.isFinal {
          let text = result.bestTranscription.formattedString
          once.run { answer.resume(returning: text) }
        } else if let error {
          // « Aucune parole » n'est pas une panne.
          let isQuiet = (error as NSError).domain == "kAFAssistantErrorDomain" && (error as NSError).code == 1110
          let detail = error.localizedDescription
          once.run { if isQuiet { answer.resume(returning: "") } else { answer.resume(throwing: Failure("speech_failed", detail: detail)) } }
        }
      }
    }
    // Relâché plus tôt, il abandonne sans prévenir.
    withExtendedLifetime(recognizer) {}
    return said
  }

  /// Une erreur peut suivre le résultat final : seule la première réponse compte.
  private nonisolated final class Once: Sendable {
    private let isDone = Mutex(false)
    func run(_ action: () -> Void) {
      let isFirst = isDone.withLock { done in
        defer { done = true }
        return !done
      }
      if isFirst { action() }
    }
  }
}
