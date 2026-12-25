import Foundation
import Network
import RelayKit

/// Une app en développement du serveur, ouverte sur cet iPhone : un port local, relié au sien par l'agent.
/// Il n'écoute que sur l'iPhone lui-même, et seulement tant que l'écran qui la montre est affiché.
actor SiteDoor {
  private let api: RelayAPI
  private let remote: UInt16
  /// Numéro pris sur l'iPhone. Il se garde d'une ouverture à l'autre : l'adresse de la page en dépend.
  private var local: UInt16?
  private var doors: [NWListener] = []
  private var visits: [UUID: Task<Void, Never>] = [:]
  private let queue = DispatchQueue(label: "relay.site")

  init(_ port: Int, api: RelayAPI) { (remote, self.api) = (UInt16(clamping: port), api) }

  /// Le même numéro que sur le serveur s'il est libre, pour que les adresses écrites dans l'app restent
  /// justes. `exactly` : sinon, rien.
  func open(exactly: Bool = false) async throws -> Int {
    if let local, !doors.isEmpty { return Int(local) }
    for number in exactly ? [remote] : [local ?? remote, 0] {
      if let port = await listen(number) {
        local = port
        return Int(port)
      }
    }
    throw Failure("site_port_unavailable")
  }

  func close() {
    for door in doors { door.cancel() }
    for visit in visits.values { visit.cancel() }
    (doors, visits) = ([], [:])
  }

  private func listen(_ number: UInt16) async -> UInt16? {
    guard let four = await door(.ipv4(.loopback), number), let port = four.port?.rawValue else { return nil }
    doors.append(four)
    // `localhost` désigne les deux adresses.
    if let six = await door(.ipv6(.loopback), port) { doors.append(six) }
    return port
  }

  private func door(_ host: NWEndpoint.Host, _ number: UInt16) async -> NWListener? {
    let tcp = NWProtocolTCP.Options()
    tcp.noDelay = true
    let rules = NWParameters(tls: nil, tcp: tcp)
    rules.requiredLocalEndpoint = .hostPort(host: host, port: NWEndpoint.Port(rawValue: number) ?? .any)
    rules.allowLocalEndpointReuse = true
    guard let door = try? NWListener(using: rules) else { return nil }
    let (answers, answer) = AsyncStream.makeStream(of: Bool.self)
    door.stateUpdateHandler = { state in
      switch state {
      case .ready: answer.yield(true)
      case .waiting, .failed, .cancelled: answer.yield(false)
      default: break
      }
    }
    door.newConnectionHandler = { [weak self] guest in Task { await self?.welcome(guest) } }
    door.start(queue: queue)
    for await isOpen in answers {
      if isOpen { return door }
      break
    }
    door.cancel()
    return nil
  }

  private func welcome(_ guest: NWConnection) {
    guard !doors.isEmpty else { return guest.cancel() }
    guest.start(queue: queue)
    let id = UUID()
    visits[id] = Task { [api, remote] in
      await Self.carry(guest, to: Int(remote), api)
      visits[id] = nil
    }
  }

  /// Une connexion de la page, du début à la fin.
  private static func carry(_ guest: NWConnection, to port: Int, _ api: RelayAPI) async {
    guard let app = try? await api.reach(port) else { return guest.cancel() }
    let end = { @Sendable in
      guest.cancel()
      app.close()
    }
    await withTaskCancellationHandler {
      await withTaskGroup(of: Bool.self) { ways in
        ways.addTask {
          while let part = await guest.read() {
            // L'app n'écoute plus, mais sa réponse est peut-être encore en route.
            do { try await app.send(.data(part)) } catch { return false }
          }
          return true
        }
        ways.addTask {
          while let message = try? await app.receive() {
            if case .data(let part) = message, await !guest.write(part) { return true }
          }
          await guest.finish()
          return true
        }
        for await isOver in ways where isOver { break }
        end()
      }
    } onCancel: { end() }
  }
}

private extension NWConnection {
  nonisolated func read() async -> Data? {
    await withCheckedContinuation { waiting in
      receive(minimumIncompleteLength: 1, maximumLength: 64 << 10) { part, _, _, _ in waiting.resume(returning: part?.isEmpty == false ? part : nil) }
    }
  }

  nonisolated func write(_ part: Data) async -> Bool {
    await withCheckedContinuation { waiting in
      send(content: part, completion: .contentProcessed { waiting.resume(returning: $0 == nil) })
    }
  }

  nonisolated func finish() async {
    await withCheckedContinuation { waiting in
      send(content: nil, contentContext: .finalMessage, isComplete: true, completion: .contentProcessed { _ in waiting.resume() })
    }
  }
}
