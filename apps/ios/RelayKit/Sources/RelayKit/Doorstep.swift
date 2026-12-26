import Foundation

/// Un serveur qui se présente de lui-même. iOS ne laisse pas une app voir les machines du réseau Tailscale :
/// l'app attend donc sur son écran d'accueil, et c'est le serveur, ou le Mac, qui l'appelle.
public enum Doorstep {
  /// Le même que `PHONE_PORT` dans `relay-protocol`.
  public static let port: UInt16 = 7411
  public static let greeting = Data("relay-phone 1\n".utf8)
  /// Un lien tient largement dans cette taille.
  public static let longest = 1024

  /// Adresse réservée à Tailscale, 100.64.0.0/10.
  public static func isTailscale(_ address: String) -> Bool {
    guard PairingLink.isAddress(address) else { return false }
    let parts = address.split(separator: ".").compactMap { UInt8($0) }
    return parts[0] == 100 && (64..<128).contains(parts[1])
  }

  /// Le lien reçu, s'il mène à une machine du réseau Tailscale. `nil` : pas un serveur Relay.
  public static func offer(_ received: Data) -> PairingLink? {
    guard received.count <= longest, received.last == UInt8(ascii: "\n") else { return nil }
    let link = try? PairingLink(String(decoding: received, as: UTF8.self))
    return link.flatMap { isTailscale($0.host) ? $0 : nil }
  }
}

/// Dernière version publiée, lue sur GitHub. Les deux apps ont le même numéro.
public struct AppRelease: Decodable, Hashable, Sendable {
  public var version: String
  /// La phrase qui résume la version, si le manifeste la donne sous une forme sûre.
  public var summary: String?

  public init(version: String) { self.version = version }

  private enum CodingKeys: CodingKey { case version, notes }

  public init(from decoder: any Decoder) throws {
    let values = try decoder.container(keyedBy: CodingKeys.self)
    version = try values.decode(String.self, forKey: .version)
    // Des notes absentes ou mal formées ne doivent pas faire taire l'annonce.
    summary = ReleaseNotes.announced(try? values.decodeIfPresent(String.self, forKey: .notes), version: version)?.title
  }

  /// `nil` si l'un des deux numéros est illisible : ne rien annoncer vaut mieux qu'annoncer à tort.
  public func isNewer(than installed: String) -> Bool? {
    guard let mine = Self.numbers(installed), let theirs = Self.numbers(version) else { return nil }
    return mine.lexicographicallyPrecedes(theirs)
  }

  static func numbers(_ version: String) -> [Int]? {
    let parts = version.split(separator: ".", omittingEmptySubsequences: false).map { Int($0) }
    guard parts.count == 3, !parts.contains(where: { $0 == nil || $0! < 0 }) else { return nil }
    return parts.compactMap(\.self)
  }
}
