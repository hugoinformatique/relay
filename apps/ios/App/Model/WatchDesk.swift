import RelayKit
import UIKit
import WatchConnectivity

/// Le guichet de la montre. Elle n'a ni jeton ni réseau : elle demande, l'iPhone lit et envoie, fenêtre
/// ouverte ou non.
nonisolated final class WatchDesk: NSObject, WCSessionDelegate, Sendable {
  static let shared = WatchDesk()

  let courier = Courier(saved: Vault.shared.data(forKey: "wristLedger")) { Vault.shared.set($0, forKey: "wristLedger") }
  @MainActor private var gist = ""

  func start() {
    guard WCSession.isSupported() else { return }
    WCSession.default.delegate = self
    WCSession.default.activate()
  }

  /// Le serveur que l'iPhone regarde.
  private var current: Server? { Vault.shared.string(forKey: Choice.current).flatMap(Vault.server) ?? Vault.servers.first }

  func state() async -> WristState {
    guard let server = current else { return WristState() }
    guard let api = Access.api(server) else { return WristState(server: server.id, trouble: Failure("unauthorized").what) }
    do { return try await WristState.read(api, server: server.id, guarded: Choice.asksFace) } catch {
      return WristState(server: server.id, trouble: (error as? Failure ?? .offline).what)
    }
  }

  /// Le dernier état, que la montre trouvera à sa prochaine ouverture.
  func publish() async {
    guard WCSession.isSupported(), WCSession.default.activationState == .activated, WCSession.default.isWatchAppInstalled else { return }
    let state = await state()
    // Une lecture manquée n'efface pas ce que la montre savait.
    guard state.trouble == nil else { return }
    try? WCSession.default.updateApplicationContext(WristPacket.pack(WristAnswer(state: state)))
  }

  /// Relire six conversations ne se justifie que si une session change d'état ou pose une question.
  @MainActor func changed(_ live: Live, _ server: Server) {
    let new = "\(server.id) \(live.ask?.request ?? "") " + live.lines.map { "\($0.session):\($0.mood.rawValue)" }.joined(separator: " ")
    guard new != gist else { return }
    gist = new
    Task { await publish() }
  }

  func handle(_ request: WristRequest) async -> WristAnswer {
    switch request {
    case .state: return WristAnswer(state: await state())
    case .deliver(let parcel):
      let api = Access.api(parcel.server)
      let outcome = await courier.deliver(parcel, through: api, guarded: Choice.asksFace)
      // La réponse part tout de suite ; l'état suit, pour que la montre n'attende pas six lectures.
      if outcome.delivered, let api {
        Task {
          await Answer.refresh(parcel.server, api)
          await publish()
        }
      }
      return WristAnswer(receipt: WristReceipt(id: parcel.id, outcome: outcome))
    }
  }

  /// iOS suspendrait l'app au milieu d'un envoi.
  @MainActor private func answer(_ request: WristRequest) async -> WristAnswer {
    let grace = Grace()
    defer { grace.end() }
    return await handle(request)
  }

  // MARK: WatchConnectivity

  func session(_ session: WCSession, activationDidCompleteWith state: WCSessionActivationState, error: (any Error)?) {
    Task { await publish() }
  }

  func sessionDidBecomeInactive(_ session: WCSession) {}

  /// Une autre montre prend la suite.
  func sessionDidDeactivate(_ session: WCSession) { session.activate() }

  func sessionWatchStateDidChange(_ session: WCSession) { Task { await publish() } }

  func session(_ session: WCSession, didReceiveMessage message: [String: Any], replyHandler: @escaping ([String: Any]) -> Void) {
    guard let request: WristRequest = WristPacket.open(message) else { return replyHandler([:]) }
    // WatchConnectivity accepte une réponse depuis n'importe quel fil.
    nonisolated(unsafe) let reply = replyHandler
    Task { reply(WristPacket.pack(await answer(request))) }
  }

  /// Ce que la montre n'a pas pu dire sur le moment. La réponse repart par la même file.
  func session(_ session: WCSession, didReceiveUserInfo userInfo: [String: Any] = [:]) {
    guard let request: WristRequest = WristPacket.open(userInfo) else { return }
    Task { _ = WCSession.default.transferUserInfo(WristPacket.pack(await answer(request))) }
  }
}

/// Le sursis qu'iOS accorde à une app en arrière-plan, rendu à la fin ou quand il expire.
private final class Grace {
  private var task = UIBackgroundTaskIdentifier.invalid

  init() { task = UIApplication.shared.beginBackgroundTask { self.end() } }

  func end() {
    guard task != .invalid else { return }
    UIApplication.shared.endBackgroundTask(task)
    task = .invalid
  }
}
