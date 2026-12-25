import Observation
import RelayKit
import SwiftTerm
import UIKit

/// Relie un terminal du serveur à l'écran. Une coupure reprend là où le flux s'était arrêté.
@Observable final class TerminalLink {
  enum State: Equatable {
    case connecting
    case live
    case lost(Failure)
    case ended
  }

  private(set) var state = State.connecting
  /// Un autre écran a imposé sa largeur : le dernier qui annonce sa taille l'emporte.
  private(set) var isForeign = false
  var title = ""

  @ObservationIgnored weak var view: TerminalView?
  @ObservationIgnored private let session: String
  @ObservationIgnored private let api: RelayAPI
  @ObservationIgnored private var size: (columns: Int, rows: Int)?
  @ObservationIgnored private var epoch: String?
  @ObservationIgnored private var position: UInt64?
  @ObservationIgnored private var outbox: AsyncStream<WireMessage>.Continuation?
  @ObservationIgnored private var expectsSnapshot = false

  init(_ session: String, api: RelayAPI) { (self.session, self.api) = (session, api) }

  /// Vit aussi longtemps que l'écran.
  func run() async {
    // Le serveur redessine à la taille annoncée : attendre de la connaître.
    while size == nil, !Task.isCancelled { try? await Task.sleep(for: .milliseconds(30)) }
    var delay = 0.5
    while !Task.isCancelled, state != .ended {
      do { try await follow { delay = 0.5 } } catch {
        if Task.isCancelled { return }
        let failure = error as? Failure ?? .offline
        state = .lost(failure)
        if failure.isFinal || failure.code == "session_not_found" || failure.code == "session_interrupted" { return }
      }
      if state != .ended { try? await Task.sleep(for: .seconds(delay)) }
      delay = min(delay * 2, 8)
    }
  }

  private func follow(ready: () -> Void) async throws {
    guard let size else { return }
    let socket = try await api.terminal(session, columns: size.columns, rows: size.rows, epoch: epoch, since: position)
    let (messages, outbox) = AsyncStream<WireMessage>.makeStream()
    self.outbox = outbox
    // Une seule file d'envoi : l'ordre des frappes est celui des doigts.
    let sender = Task {
      for await message in messages {
        do { try await socket.send(message) } catch { socket.close() }
      }
    }
    defer {
      self.outbox = nil
      outbox.finish()
      sender.cancel()
      socket.close()
    }
    try await withTaskCancellationHandler {
      while true {
        switch try await socket.receive() {
        case .text(let text):
          guard let message: ServerMessage = try? RelayAPI.decode(from: Data(text.utf8)) else { continue }
          if case .hello = message {
            ready()
            state = .live
            sendTheme()
          }
          handle(message)
          if state == .ended { return }
        case .data(let data):
          guard let frame = TerminalFrame(data) else { continue }
          if frame.kind == .snapshot { view?.feed(text: "\u{1b}c") }
          view?.feed(byteArray: ArraySlice(frame.bytes))
          position = frame.next
        }
      }
    } onCancel: { socket.close() }
  }

  private func handle(_ message: ServerMessage) {
    switch message {
    case .hello(let hello):
      if hello.epoch != epoch { position = nil }
      epoch = hello.epoch
      compare(hello.cols, hello.rows)
    case .snapshot(let screen): compare(screen.cols, screen.rows)
    case .resized(let screen): compare(screen.cols, screen.rows)
    case .ended: state = .ended
    case .unknown: break
    }
  }

  private func compare(_ columns: Int, _ rows: Int) {
    guard let size else { return }
    isForeign = columns != size.columns
  }

  // MARK: Depuis l'écran

  func resized(_ columns: Int, _ rows: Int) {
    guard columns > 1, rows > 1, size?.columns != columns || size?.rows != rows else { return }
    size = (columns, rows)
    claim()
  }

  /// Annonce la taille de cet écran.
  func claim() { if let size { control(.resize(.init(cols: size.columns, rows: size.rows))) } }

  func sendTheme() {
    guard let view else { return }
    control(.theme(.init(background: view.nativeBackgroundColor.hexText, foreground: view.nativeForegroundColor.hexText)))
  }

  func type(_ bytes: [UInt8]) { outbox?.yield(.data(Data(bytes))) }

  /// Colle un texte, sans caractère de contrôle : seuls restent la tabulation et les retours à la ligne.
  func paste(_ text: String) {
    guard let view else { return }
    let safe = String(String.UnicodeScalarView(text.unicodeScalars.filter { $0 == "\t" || $0 == "\n" || $0 == "\r" || $0.properties.generalCategory != .control }))
      .replacingOccurrences(of: "\r\n", with: "\r").replacingOccurrences(of: "\n", with: "\r")
    let framed = view.getTerminal().bracketedPasteMode
    type((framed ? [0x1B, 0x5B, 0x32, 0x30, 0x30, 0x7E] : []) + Array(safe.utf8) + (framed ? [0x1B, 0x5B, 0x32, 0x30, 0x31, 0x7E] : []))
  }

  private func control(_ message: ClientMessage) {
    guard let data = try? JSONEncoder().encode(message) else { return }
    outbox?.yield(.text(String(decoding: data, as: UTF8.self)))
  }
}
