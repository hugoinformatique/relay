import Foundation
// Sur un appareil Apple, Foundation seul ne donne pas tout de CGPoint et CGRect.
#if canImport(CoreGraphics)
import CoreGraphics
#endif

/// Où se trouve une image dans son cadre : entière d'abord, puis agrandie et déplacée à deux doigts.
/// Les traits se rangent en pixels de l'image : ils restent à leur place quel que soit l'agrandissement.
public struct Framing: Equatable, Sendable {
  public static let closest = 6.0

  /// En pixels.
  public private(set) var image: CGSize
  /// En points de l'écran.
  public private(set) var frame: CGSize
  public private(set) var zoom = 1.0
  /// Écart, en points, entre le milieu de l'image et celui du cadre.
  private var shift = CGPoint.zero

  public init(image: CGSize, frame: CGSize = .zero) { (self.image, self.frame) = (image, frame) }

  /// Points d'écran pour un pixel de l'image.
  public var scale: Double {
    guard image.width > 0, image.height > 0, frame.width > 0, frame.height > 0 else { return 1 }
    return min(frame.width / image.width, frame.height / image.height) * zoom
  }

  /// La place de l'image dans le cadre.
  public var rect: CGRect {
    let points = scale
    let width: Double = image.width * points
    let height: Double = image.height * points
    let x: Double = (frame.width - width) / 2 + shift.x
    let y: Double = (frame.height - height) / 2 + shift.y
    return CGRect(x: x, y: y, width: width, height: height)
  }

  /// Le pixel sous ce point du cadre, ramené au bord quand le doigt en sort.
  public func pixel(at point: CGPoint) -> CGPoint {
    let origin = rect.origin
    return CGPoint(x: min(max((point.x - origin.x) / scale, 0), image.width), y: min(max((point.y - origin.y) / scale, 0), image.height))
  }

  /// Le clavier ou la rotation changent la place : l'agrandissement reste.
  public mutating func fit(in frame: CGSize) {
    self.frame = frame
    hold()
  }

  /// Agrandit sans faire bouger ce qui se trouve sous `anchor`.
  public mutating func magnify(by factor: Double, around anchor: CGPoint) {
    let (before, origin) = (scale, rect.origin)
    zoom = min(max(zoom * factor, 1), Self.closest)
    let grown = scale / before
    let wanted = CGPoint(x: anchor.x - (anchor.x - origin.x) * grown, y: anchor.y - (anchor.y - origin.y) * grown)
    shift = CGPoint(x: wanted.x - (frame.width - image.width * scale) / 2, y: wanted.y - (frame.height - image.height * scale) / 2)
    hold()
  }

  public mutating func move(by delta: CGSize) {
    shift.x += delta.width
    shift.y += delta.height
    hold()
  }

  /// L'image ne quitte pas le cadre : au plus, son bord touche celui du cadre.
  private mutating func hold() {
    let room = CGSize(width: max(0, image.width * scale - frame.width) / 2, height: max(0, image.height * scale - frame.height) / 2)
    shift = CGPoint(x: min(max(shift.x, -room.width), room.width), y: min(max(shift.y, -room.height), room.height))
  }
}

public enum Annotation {
  /// Le trait, en part de la largeur de l'image : la même épaisseur sur tous les écrans.
  public static func width(over image: CGSize) -> Double { max(4, min(image.width, image.height) * 0.012) }

  /// Ce que l'agent reçoit avec la capture, écrit comme le ferait la personne.
  public static func message(note: String, page: String, screen: CGSize, isDrawn: Bool) -> String {
    let context = tr("Capture de la page \(page), affichée sur un écran de \(Int(screen.width.rounded())) × \(Int(screen.height.rounded())) points.")
      + (isDrawn ? " " + tr("Les traits rouges sont de moi, dessinés par-dessus pour montrer les endroits.") : "")
    let note = note.trimmingCharacters(in: .whitespacesAndNewlines)
    return (note.isEmpty ? context : "\(note)\n\n\(context)").bare
  }
}
