import SwiftUI
#if !os(watchOS)
import UIKit
#endif

/// Les couleurs de Relay, reprises de `apps/desktop/src/styles/tokens.css`.
nonisolated enum Ink {
  static let accent = dynamic(0x2F5070, 0xA6C3DE)
  /// Fond d'un bouton principal, sous du texte blanc.
  static let action = dynamic(0x2F5070, 0x41709D)
  /// La goutte : vivante, elle dit « au travail » et rien d'autre.
  static let water = dynamic(0x4A769E, 0x8FB6D9)
  static let ok = dynamic(0x135C40, 0x74CCA4)
  static let warn = dynamic(0x7C5000, 0xE2B562)
  static let danger = dynamic(0xA42A23, 0xF49A93)
  /// Textes secondaires. Le gris d'iOS manque de contraste sur ces fonds teintés.
  static let soft = dynamic(0x56626F, 0x9AA6B3)
  static let page = dynamic(0xEBF0F5, 0x0E1217)
  static let card = dynamic(0xFBFCFD, 0x181E25)
  static let sunken = dynamic(0xE6EDF3, 0x212932)
  static let added = dynamic(0xE1F1EA, 0x15302A)
  static let removed = dynamic(0xF8E6E4, 0x3A2023)

  #if os(watchOS)
  /// La montre est toujours sombre.
  private static func dynamic(_ light: Int, _ dark: Int) -> Color {
    Color(red: Double(dark >> 16 & 0xFF) / 255, green: Double(dark >> 8 & 0xFF) / 255, blue: Double(dark & 0xFF) / 255)
  }
  #else
  static let terminalBack = uiDynamic(0xFCFDFE, 0x15191D)
  static let terminalFront = uiDynamic(0x12171C, 0xEEF1F4)

  private static func dynamic(_ light: Int, _ dark: Int) -> Color { Color(uiColor: uiDynamic(light, dark)) }

  private static func uiDynamic(_ light: Int, _ dark: Int) -> UIColor {
    UIColor { $0.userInterfaceStyle == .dark ? UIColor(hex: dark) : UIColor(hex: light) }
  }
  #endif
}

#if !os(watchOS)
nonisolated extension UIColor {
  convenience init(hex: Int) {
    self.init(red: Double(hex >> 16 & 0xFF) / 255, green: Double(hex >> 8 & 0xFF) / 255, blue: Double(hex & 0xFF) / 255, alpha: 1)
  }

  /// `#rrggbb`, le format que l'agent transmet aux programmes du terminal.
  var hexText: String {
    var (red, green, blue, alpha): (CGFloat, CGFloat, CGFloat, CGFloat) = (0, 0, 0, 0)
    getRed(&red, green: &green, blue: &blue, alpha: &alpha)
    return String(format: "#%02x%02x%02x", Int(red * 255), Int(green * 255), Int(blue * 255))
  }
}
#endif

/// Une goutte prête à tomber : la marque de Relay.
nonisolated struct DropShape: Shape {
  func path(in rect: CGRect) -> Path {
    let side = min(rect.width, rect.height)
    let box = CGRect(x: rect.midX - side / 2, y: rect.midY - side / 2, width: side, height: side)
    func at(_ x: Double, _ y: Double) -> CGPoint { CGPoint(x: box.minX + side * x, y: box.minY + side * y) }
    var path = Path()
    path.move(to: at(0.5, 0.02))
    path.addCurve(to: at(0.88, 0.62), control1: at(0.58, 0.18), control2: at(0.88, 0.4))
    path.addCurve(to: at(0.5, 0.98), control1: at(0.88, 0.83), control2: at(0.71, 0.98))
    path.addCurve(to: at(0.12, 0.62), control1: at(0.29, 0.98), control2: at(0.12, 0.83))
    path.addCurve(to: at(0.5, 0.02), control1: at(0.12, 0.4), control2: at(0.42, 0.18))
    path.closeSubpath()
    return path
  }
}
