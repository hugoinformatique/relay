import Foundation

/// Contenu du QR code affiché par l'app Mac ou `relay-agent pair` : `relay://pair?v=1&host=…&port=…&fp=…&code=…&name=…`.
public struct PairingLink: Hashable, Sendable {
  public var host: String
  public var port: Int
  /// SHA-256 du certificat de l'agent, en 64 chiffres hexadécimaux.
  public var fingerprint: String
  public var code: String
  public var name: String

  public enum Refusal: Error, Equatable {
    case notRelay
    /// Écrit par une app Mac plus récente que cette app.
    case newer
    case damaged
  }

  public init(host: String, port: Int, fingerprint: String, code: String, name: String) {
    (self.host, self.port, self.fingerprint, self.code, self.name) = (host, port, fingerprint, code, name)
  }

  public init(_ text: String) throws(Refusal) {
    let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
    guard let link = URLComponents(string: text), link.scheme?.lowercased() == "relay", link.host == "pair" else {
      throw .notRelay
    }
    var fields: [String: String] = [:]
    for item in link.queryItems ?? [] { fields[item.name] = item.value }
    guard let version = fields["v"].flatMap(Int.init) else { throw .damaged }
    guard version == 1 else { throw .newer }
    guard
      let host = fields["host"], Self.isAddress(host),
      let port = fields["port"].flatMap(Int.init), (1...65_535).contains(port),
      let fingerprint = fields["fp"]?.lowercased(), fingerprint.count == 64, fingerprint.allSatisfy(\.isHexDigit),
      let code = fields["code"], !code.isEmpty, code.count <= 64,
      code.allSatisfy({ $0.isASCII && ($0.isLetter || $0.isNumber) })
    else { throw .damaged }
    self.host = host
    self.port = port
    self.fingerprint = fingerprint
    self.code = code
    let name = fields["name"]?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
    self.name = name.isEmpty ? host : String(name.prefix(60))
  }

  /// Une adresse IPv4 et rien d'autre : le lien vient de l'extérieur, il ne doit mener nulle part ailleurs.
  static func isAddress(_ text: String) -> Bool {
    let parts = text.split(separator: ".", omittingEmptySubsequences: false)
    return parts.count == 4 && parts.allSatisfy { $0.count <= 3 && $0.allSatisfy(\.isNumber) && UInt8($0) != nil }
  }
}
