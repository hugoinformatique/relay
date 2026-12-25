import Foundation
import RelayKit
import Security

/// Un serveur relié à cet iPhone. `id` est l'identifiant que l'agent a donné à l'appareil.
nonisolated struct Server: Codable, Hashable, Sendable, Identifiable {
  var id: String
  var name: String
  var host: String
  var port: Int
  var fingerprint: String

  static let demo = Server(id: "demo", name: "Démonstration", host: "", port: 0, fingerprint: "")
  var isDemo: Bool { id == Self.demo.id }
}

nonisolated struct Secrets: Codable, Sendable {
  var token: String
  /// Clé AES connue de l'iPhone et du serveur seulement. Elle ouvre ce qu'Apple transporte.
  var sealKey: String
}

/// Ce que l'app, l'île et les notifications partagent. Les secrets restent dans le Trousseau, sur cet
/// iPhone seulement ; le reste est dans les réglages du groupe.
nonisolated enum Vault {
  static let group = Bundle.main.object(forInfoDictionaryKey: "RelayGroup") as? String ?? "group.fr.hugoinformatique.relay.ios"
  static var shared: UserDefaults { UserDefaults(suiteName: group) ?? .standard }

  private static let serversKey = "servers"
  private static let service = "relay.server"

  static var servers: [Server] {
    get { shared.data(forKey: serversKey).flatMap { try? JSONDecoder().decode([Server].self, from: $0) } ?? [] }
    set { shared.set(try? JSONEncoder().encode(newValue), forKey: serversKey) }
  }

  /// La démonstration repart de zéro à chaque ouverture, ses brouillons aussi.
  static func forgetDemo() {
    for key in shared.dictionaryRepresentation().keys where key.hasPrefix("draft.demo-") { shared.removeObject(forKey: key) }
  }

  static func server(_ id: String) -> Server? { id == Server.demo.id ? .demo : servers.first { $0.id == id } }

  static func add(_ server: Server, _ secrets: Secrets) throws {
    try write(secrets, server.id)
    servers = servers.filter { $0.id != server.id } + [server]
  }

  static func remove(_ id: String) {
    servers.removeAll { $0.id == id }
    #if targetEnvironment(simulator)
    shared.removeObject(forKey: "secret.\(id)")
    #else
    SecItemDelete(query(id) as CFDictionary)
    #endif
  }

  static func secrets(_ id: String) -> Secrets? {
    #if targetEnvironment(simulator)
    // Sans signature, le simulateur ne partage pas le Trousseau entre l'app et ses extensions.
    let data = shared.data(forKey: "secret.\(id)")
    #else
    var search = query(id)
    search[kSecReturnData] = true
    var found: CFTypeRef?
    guard SecItemCopyMatching(search as CFDictionary, &found) == errSecSuccess else { return nil }
    let data = found as? Data
    #endif
    return data.flatMap { try? JSONDecoder().decode(Secrets.self, from: $0) }
  }

  static func seal(_ id: String) -> Seal? {
    if id == Server.demo.id { return Seal(base64: demoKey) }
    return secrets(id).flatMap { Seal(base64: $0.sealKey) }
  }

  /// La démonstration n'a rien à cacher : sa clé n'ouvre que ses propres données inventées.
  private static let demoKey = Data(repeating: 7, count: 32).base64EncodedString()

  private static func query(_ id: String) -> [CFString: Any] {
    [
      kSecClass: kSecClassGenericPassword, kSecAttrService: service, kSecAttrAccount: id,
      // Un groupe d'apps sert aussi de groupe de Trousseau.
      kSecAttrAccessGroup: group, kSecUseDataProtectionKeychain: true,
    ]
  }

  private static func write(_ secrets: Secrets, _ id: String) throws {
    let data = try JSONEncoder().encode(secrets)
    #if targetEnvironment(simulator)
    shared.set(data, forKey: "secret.\(id)")
    #else
    SecItemDelete(query(id) as CFDictionary)
    var item = query(id)
    item[kSecValueData] = data
    // L'île et les notifications se lisent téléphone verrouillé, une fois déverrouillé depuis son démarrage.
    item[kSecAttrAccessible] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
    let status = SecItemAdd(item as CFDictionary, nil)
    guard status == errSecSuccess else { throw Failure("vault_failed", detail: "Trousseau : \(status)") }
    #endif
  }
}

/// L'accès à un serveur, le même dans l'app, un bouton de l'île ou un widget.
nonisolated enum Access {
  static let demo = DemoServer(folder: Bundle.main.url(forResource: "Demo", withExtension: nil) ?? Bundle.main.bundleURL)

  static func api(_ server: Server, connections: Int = 6) -> RelayAPI? {
    if server.isDemo { return RelayAPI(demo) }
    guard let secrets = Vault.secrets(server.id) else { return nil }
    return RelayAPI(PinnedWire(host: server.host, port: server.port, fingerprint: server.fingerprint, token: secrets.token, connections: connections))
  }

  static func api(_ id: String) -> RelayAPI? { Vault.server(id).flatMap { api($0) } }
}

/// Choix de l'utilisateur, lus aussi par les extensions.
nonisolated enum Choice {
  static let island = "island"
  static let faceForApproval = "faceForApproval"
  static let current = "currentServer"
  static let asks = "notifyAsks"
  static let done = "notifyDone"
  static let limits = "notifyLimits"

  /// Face ID ne se demande que dans l'app : l'île, les widgets et les notifications n'autorisent alors rien.
  static var asksFace: Bool { isOn(faceForApproval, default: false) }

  static func isOn(_ key: String, default value: Bool = true) -> Bool {
    Vault.shared.object(forKey: key) == nil ? value : Vault.shared.bool(forKey: key)
  }
}
