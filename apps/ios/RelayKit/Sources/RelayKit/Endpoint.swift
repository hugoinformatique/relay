import Foundation

/// Décide de la fin d'une phrase à partir du volume, entre 0 et 1.
public struct Endpoint: Sendable {
  public enum Verdict: Sendable, Equatable {
    case listen
    /// La personne a parlé, puis s'est tue.
    case done
    /// Personne n'a parlé.
    case nothing
  }

  public static let silence = 1.8
  static let wait = 8.0
  static let longest = 120.0
  /// Moins, c'est un choc ou un clic.
  private static let word = 0.2
  private static let loud = 0.12

  private var floor = 1.0
  private var spoken = 0.0
  private var quiet = 0.0
  private var total = 0.0

  public init() {}

  public var hasSpoken: Bool { spoken >= Self.word }

  public mutating func feed(_ level: Double, after seconds: Double) -> Verdict {
    total += seconds
    // Dans une voiture, le bruit de fond n'est jamais nul : la voix se mesure au-dessus de lui.
    floor = min(floor, level)
    if level > max(Self.loud, min(floor + 0.2, 0.6)) {
      spoken += seconds
      quiet = 0
    } else {
      quiet += seconds
    }
    if total >= Self.longest { return hasSpoken ? .done : .nothing }
    if hasSpoken { return quiet >= Self.silence ? .done : .listen }
    return total >= Self.wait ? .nothing : .listen
  }
}
