#if canImport(CryptoKit)
import CryptoKit
import Foundation

/// Ouvre ce que l'agent a scellé pour cet iPhone. Apple transporte le message sans pouvoir le lire.
public struct Seal: Sendable {
  static let context = Data("relay-push-v1".utf8)
  private let key: SymmetricKey

  public init?(base64 text: String) {
    guard let data = Data(base64Encoded: text), data.count == 32 else { return nil }
    key = SymmetricKey(data: data)
  }

  /// Une clé neuve, en base64, telle que l'agent l'attend.
  public static func newKey() -> String {
    SymmetricKey(size: .bits256).withUnsafeBytes { Data($0) }.base64EncodedString()
  }

  public func open(_ sealed: String) throws -> Data {
    guard let data = Data(base64Encoded: sealed) else { throw Failure("seal_failed") }
    do { return try AES.GCM.open(AES.GCM.SealedBox(combined: data), using: key, authenticating: Self.context) } catch {
      throw Failure("seal_failed")
    }
  }

  public func open(_ sealed: String) throws -> Live { try RelayAPI.decode(from: open(sealed) as Data) }

  /// Même format que l'agent : une activité lancée par l'app se lit par le même chemin.
  public func close(_ live: Live) throws -> String {
    let box = try AES.GCM.seal(RelayAPI.encoder.encode(live), using: key, authenticating: Self.context)
    guard let data = box.combined else { throw Failure("seal_failed") }
    return data.base64EncodedString()
  }
}
#endif
