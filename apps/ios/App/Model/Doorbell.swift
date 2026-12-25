import Foundation
import RelayKit

/// Attend qu'un serveur se présente, tant que l'écran d'accueil est affiché. Rien n'écoute le reste du temps.
@Observable final class Doorbell {
  enum State { case idle, noTailscale, waiting }

  private(set) var state = State.idle
  /// Un serveur par certificat, avec son lien le plus récent : le code à usage unique est renouvelé.
  private(set) var offers: [PairingLink] = []
  /// Ceux que l'utilisateur a écartés : ils restent dans la liste, sans s'ouvrir d'eux-mêmes.
  private(set) var declined: Set<String> = []

  func decline(_ link: PairingLink) { declined.insert(link.fingerprint) }
  func latest(_ link: PairingLink) -> PairingLink { offers.first { $0.fingerprint == link.fingerprint } ?? link }

  /// Se termine avec la tâche qui l'appelle. L'adresse Tailscale peut arriver plus tard, ou changer.
  func listen() async {
    (offers, declined) = ([], [])
    defer { state = .idle }
    while !Task.isCancelled {
      guard let address = TailscaleAddress.current, let porch = Porch(address) else {
        state = .noTailscale
        try? await Task.sleep(for: .seconds(2))
        continue
      }
      state = .waiting
      let watch = Task {
        while !Task.isCancelled, TailscaleAddress.current == address { try? await Task.sleep(for: .seconds(2)) }
        porch.close()
      }
      await withTaskCancellationHandler {
        for await link in porch.visitors { received(link) }
      } onCancel: {
        porch.close()
      }
      watch.cancel()
    }
  }

  private func received(_ link: PairingLink) {
    if let index = offers.firstIndex(where: { $0.fingerprint == link.fingerprint }) { offers[index] = link } else { offers.append(link) }
  }
}

/// Adresse de cet iPhone dans le réseau Tailscale. Seulement sur une interface de VPN : des opérateurs
/// mobiles donnent des adresses de la même plage, et leurs abonnés ne doivent pas pouvoir appeler l'app.
nonisolated enum TailscaleAddress {
  static var current: String? {
    var list: UnsafeMutablePointer<ifaddrs>?
    guard getifaddrs(&list) == 0 else { return nil }
    defer { freeifaddrs(list) }
    for entry in sequence(first: list, next: { $0?.pointee.ifa_next }) {
      guard let interface = entry?.pointee, let address = interface.ifa_addr, address.pointee.sa_family == UInt8(AF_INET) else { continue }
      let name = String(cString: interface.ifa_name)
      guard name.hasPrefix("utun") || (Phone.isSimulator && name.hasPrefix("lo")) else { continue }
      var text = [CChar](repeating: 0, count: Int(NI_MAXHOST))
      guard getnameinfo(address, socklen_t(address.pointee.sa_len), &text, socklen_t(text.count), nil, 0, NI_NUMERICHOST) == 0 else { continue }
      let found = String(decoding: text.prefix { $0 != 0 }.map(UInt8.init(bitPattern:)), as: UTF8.self)
      if Doorstep.isTailscale(found) { return found }
    }
    return nil
  }
}

/// La prise TCP de l'app, ouverte sur l'adresse Tailscale et nulle part ailleurs. Une prise ordinaire plutôt
/// que `NWListener`, qui laisse expirer les connexions venues d'un VPN sur des versions récentes de macOS.
private nonisolated final class Porch: Sendable {
  let visitors: AsyncStream<PairingLink>
  private let doors: AsyncStream<PairingLink>.Continuation
  private let source: any DispatchSourceRead

  init?(_ address: String) {
    var place = sockaddr_in()
    place.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
    place.sin_family = sa_family_t(AF_INET)
    place.sin_port = Doorstep.port.bigEndian
    guard inet_pton(AF_INET, address, &place.sin_addr) == 1 else { return nil }
    let door = socket(AF_INET, SOCK_STREAM, 0)
    guard door >= 0 else { return nil }
    var yes: Int32 = 1
    setsockopt(door, SOL_SOCKET, SO_REUSEADDR, &yes, socklen_t(MemoryLayout<Int32>.size))
    let bound = withUnsafePointer(to: &place) {
      $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { bind(door, $0, socklen_t(MemoryLayout<sockaddr_in>.size)) }
    }
    guard bound == 0, Darwin.listen(door, 4) == 0, fcntl(door, F_SETFL, O_NONBLOCK) == 0 else {
      Darwin.close(door)
      return nil
    }
    let (visitors, doors) = AsyncStream.makeStream(of: PairingLink.self, bufferingPolicy: .bufferingNewest(8))
    // Un visiteur à la fois, quelques secondes au plus.
    let source = DispatchSource.makeReadSource(fileDescriptor: door, queue: DispatchQueue(label: "relay.accueil"))
    source.setEventHandler {
      let visitor = accept(door, nil, nil)
      guard visitor >= 0 else { return }
      defer { Darwin.close(visitor) }
      if let link = Self.greet(visitor) { doors.yield(link) }
    }
    source.setCancelHandler {
      Darwin.close(door)
      doors.finish()
    }
    (self.visitors, self.doors, self.source) = (visitors, doors, source)
    source.activate()
  }

  func close() { source.cancel() }

  private static func greet(_ visitor: Int32) -> PairingLink? {
    var (limit, yes) = (timeval(tv_sec: 2, tv_usec: 0), Int32(1))
    setsockopt(visitor, SOL_SOCKET, SO_RCVTIMEO, &limit, socklen_t(MemoryLayout<timeval>.size))
    setsockopt(visitor, SOL_SOCKET, SO_SNDTIMEO, &limit, socklen_t(MemoryLayout<timeval>.size))
    // Un visiteur parti trop tôt ne doit pas arrêter l'app.
    setsockopt(visitor, SOL_SOCKET, SO_NOSIGPIPE, &yes, socklen_t(MemoryLayout<Int32>.size))
    // La prise acceptée hérite du mode sans attente de la porte.
    _ = fcntl(visitor, F_SETFL, 0)
    let greeting = [UInt8](Doorstep.greeting)
    guard send(visitor, greeting, greeting.count, 0) == greeting.count else { return nil }
    let end = ContinuousClock.now + .seconds(3)
    var received = Data()
    var part = [UInt8](repeating: 0, count: Doorstep.longest)
    while received.last != UInt8(ascii: "\n"), received.count <= Doorstep.longest, ContinuousClock.now < end {
      let count = recv(visitor, &part, part.count, 0)
      guard count > 0 else { return nil }
      received.append(contentsOf: part[..<count])
    }
    return Doorstep.offer(received)
  }
}
