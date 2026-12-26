import RelayKit
import SwiftUI
import WatchConnectivity
import WatchKit

/// Ce que la montre sait, et ce qu'elle a encore à dire. Tout vient de l'iPhone et repart par lui.
@Observable final class WristModel: NSObject, WCSessionDelegate {
  nonisolated struct Outgoing: Codable, Hashable, Identifiable {
    enum Stage: Codable, Hashable {
      case sending
      /// Confié à WatchConnectivity, qui le portera quand l'iPhone sera joignable.
      case waiting
      case done(WristOutcome)
    }

    var parcel: WristParcel
    var stage: Stage
    var id: UUID { parcel.id }
  }

  private(set) var state: WristState? { didSet { save(state, "state") } }
  private(set) var outbox: [Outgoing] = [] { didSet { save(outbox, "outbox") } }
  private(set) var unreachable = false
  /// Ce qui vient d'être dicté ou touché, avec son sort.
  var sheet: WristParcel?
  var path: [String] = []
  /// Écran demandé par `-relayDemo`, pour les captures : des données inventées, aucun iPhone.
  @ObservationIgnored let demo = UserDefaults.standard.string(forKey: "relayDemo")

  override init() {
    super.init()
    if let demo {
      play(demo)
      return
    }
    state = Self.saved("state")
    outbox = Self.saved("outbox") ?? []
    guard WCSession.isSupported() else { return }
    WCSession.default.delegate = self
    WCSession.default.activate()
  }

  private var isLinked: Bool { demo == nil && WCSession.default.activationState == .activated }

  func session(_ id: String) -> WristSession? { state?.sessions.first { $0.id == id } }

  /// Ce qui n'est pas encore arrivé, ou ne le sera pas sans vous.
  var unsettled: [Outgoing] {
    outbox.filter { if case .done(let outcome) = $0.stage { !outcome.delivered } else { true } }
  }

  // MARK: Lecture

  func refresh() {
    guard isLinked, WCSession.default.isReachable else { return }
    WCSession.default.sendMessage(WristPacket.pack(WristRequest.state), replyHandler: { @Sendable packet in
      let answer: WristAnswer? = WristPacket.open(packet)
      Task { @MainActor [weak self] in self?.receive(answer) }
    }, errorHandler: nil)
  }

  private func receive(_ answer: WristAnswer?) {
    if var new = answer?.state {
      // Une lecture manquée garde les sessions déjà connues, avec la raison.
      if new.trouble != nil, new.sessions.isEmpty, new.server == state?.server { new.sessions = state?.sessions ?? [] }
      withAnimation { state = new }
    }
    if let receipt = answer?.receipt, let index = outbox.firstIndex(where: { $0.id == receipt.id }) {
      outbox[index].stage = .done(receipt.outcome)
      WKInterfaceDevice.current().play(receipt.outcome.delivered ? .success : .failure)
    }
  }

  // MARK: Envoi

  func compose(_ text: String, for session: WristSession) {
    let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !text.isEmpty else { return }
    sheet = WristParcel(server: state?.server ?? "", session: session.id, action: session.dictated(text), label: text)
  }

  func compose(_ reply: QuickReply, to ask: WristAsk, of session: WristSession) {
    sheet = WristParcel(server: state?.server ?? "", session: session.id, action: .reply(request: ask.request, reply.reply), label: reply.label)
  }

  func stage(of parcel: WristParcel) -> Outgoing.Stage? { outbox.first { $0.id == parcel.id }?.stage }

  func send(_ parcel: WristParcel) {
    // Les envois arrivés n'ont plus rien à montrer.
    outbox.removeAll { $0.id == parcel.id || $0.stage == .done(.sent) || $0.stage == .done(.queued) }
    outbox.append(Outgoing(parcel: parcel, stage: .sending))
    if demo != nil { return }
    guard isLinked, WCSession.default.isReachable else { return hold(parcel) }
    WCSession.default.sendMessage(WristPacket.pack(WristRequest.deliver(parcel)), replyHandler: { @Sendable packet in
      let answer: WristAnswer? = WristPacket.open(packet)
      Task { @MainActor [weak self] in self?.receive(answer) }
    }, errorHandler: { @Sendable _ in
      // Peut-être arrivé quand même : l'identifiant empêche l'iPhone de l'envoyer deux fois.
      Task { @MainActor [weak self] in self?.hold(parcel) }
    })
  }

  /// L'iPhone ne répond pas : le message part dans la file de WatchConnectivity, qui survit à la montre.
  private func hold(_ parcel: WristParcel) {
    guard let index = outbox.firstIndex(where: { $0.id == parcel.id }) else { return }
    if case .done = outbox[index].stage { return }
    outbox[index].stage = .waiting
    // Avant l'activation, rien ne se confie : `resume` s'en charge ensuite.
    guard isLinked, transfer(of: parcel.id) == nil else { return }
    _ = WCSession.default.transferUserInfo(WristPacket.pack(WristRequest.deliver(parcel)))
  }

  private func transfer(of id: UUID) -> WCSessionUserInfoTransfer? {
    WCSession.default.outstandingUserInfoTransfers.first {
      guard case .deliver(let parcel)? = WristPacket.open($0.userInfo, as: WristRequest.self) else { return false }
      return parcel.id == id
    }
  }

  /// Vrai tant que le message n'a pas quitté la montre.
  func canCancel(_ parcel: WristParcel) -> Bool {
    demo != nil || transfer(of: parcel.id)?.isTransferring == true
  }

  func cancel(_ parcel: WristParcel) {
    if demo == nil {
      guard let transfer = transfer(of: parcel.id), transfer.isTransferring else { return }
      transfer.cancel()
    }
    forget(parcel)
  }

  func forget(_ parcel: WristParcel) { outbox.removeAll { $0.id == parcel.id } }

  /// Un envoi interrompu par la fermeture de l'app reprend, sous le même identifiant.
  private func resume() {
    for item in outbox where item.stage == .sending || item.stage == .waiting { hold(item.parcel) }
  }

  // MARK: Mémoire

  private func save(_ value: some Encodable, _ key: String) {
    guard demo == nil else { return }
    UserDefaults.standard.set(try? JSONEncoder().encode(value), forKey: key)
  }

  private static func saved<T: Decodable>(_ key: String) -> T? {
    UserDefaults.standard.data(forKey: key).flatMap { try? JSONDecoder().decode(T.self, from: $0) }
  }

  // MARK: WatchConnectivity

  nonisolated func session(_ session: WCSession, activationDidCompleteWith activationState: WCSessionActivationState, error: (any Error)?) {
    let answer: WristAnswer? = WristPacket.open(session.receivedApplicationContext)
    let reachable = session.isReachable
    Task { @MainActor in
      receive(answer)
      unreachable = !reachable
      resume()
      refresh()
    }
  }

  nonisolated func sessionReachabilityDidChange(_ session: WCSession) {
    let reachable = session.isReachable
    Task { @MainActor in
      unreachable = !reachable
      if reachable { refresh() }
    }
  }

  nonisolated func session(_ session: WCSession, didReceiveApplicationContext applicationContext: [String: Any]) {
    let answer: WristAnswer? = WristPacket.open(applicationContext)
    Task { @MainActor in receive(answer) }
  }

  /// La réponse à un envoi différé.
  nonisolated func session(_ session: WCSession, didReceiveUserInfo userInfo: [String: Any] = [:]) {
    let answer: WristAnswer? = WristPacket.open(userInfo)
    Task { @MainActor in receive(answer) }
  }

  // MARK: Démonstration

  private func play(_ screen: String) {
    var sample = WristState.sample
    // La question et la demande passent devant, comme sur un vrai serveur.
    if screen == "question" || screen == "demande" { sample.sessions.swapAt(0, screen == "question" ? 1 : 2) }
    state = sample
    switch screen {
    case "session", "question", "demande": path = [sample.sessions[0].id]
    case "injoignable":
      unreachable = true
      outbox = [Outgoing(parcel: WristParcel(server: "demo", session: sample.sessions[0].id, action: .say(""), label: "Ajoute le prix de la révision"), stage: .waiting)]
    case "attente":
      unreachable = true
      let parcel = WristParcel(server: "demo", session: sample.sessions[0].id, action: .say(""), label: "Ajoute le prix de la révision")
      (outbox, sheet) = ([Outgoing(parcel: parcel, stage: .waiting)], parcel)
    case "envoi": compose("Ajoute le prix de la révision et relance les tests", for: sample.sessions[0])
    default: break
    }
  }
}
