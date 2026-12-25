import Foundation

/// Trame binaire d'un terminal : `type (1 octet) | position (u64 gros-boutiste) | octets`.
public struct TerminalFrame: Hashable, Sendable {
  public enum Kind: UInt8, Sendable {
    case output = 1
    /// Écran entier : le terminal se vide avant de l'écrire.
    case snapshot = 2
  }

  static let header = 9

  public var kind: Kind
  public var position: UInt64
  public var bytes: Data

  public init(kind: Kind, position: UInt64, bytes: Data) {
    (self.kind, self.position, self.bytes) = (kind, position, bytes)
  }

  public init?(_ data: Data) {
    guard data.count >= Self.header, let kind = data.first.flatMap(Kind.init) else { return nil }
    self.kind = kind
    position = data.dropFirst().prefix(8).reduce(0) { $0 << 8 | UInt64($1) }
    bytes = Data(data.dropFirst(Self.header))
  }

  public var encoded: Data {
    Data([kind.rawValue]) + (0..<8).reversed().map { UInt8(truncatingIfNeeded: position >> ($0 * 8)) } + bytes
  }

  /// Position à demander pour reprendre juste après cette trame.
  public var next: UInt64 { kind == .snapshot ? position : position + UInt64(bytes.count) }
}
