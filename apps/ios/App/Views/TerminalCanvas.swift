import SwiftTerm
import SwiftUI
import UIKit

/// Le terminal lui-même, dessiné par SwiftTerm aux couleurs de Relay.
struct TerminalCanvas: UIViewRepresentable {
  var link: TerminalLink
  var fontSize: CGFloat
  @Environment(\.colorScheme) private var scheme

  func makeCoordinator() -> Coordinator { Coordinator(link) }

  func makeUIView(context: Context) -> TerminalView {
    let view = TerminalView(frame: CGRect(x: 0, y: 0, width: 390, height: 600), font: Self.font(fontSize))
    view.terminalDelegate = context.coordinator
    // La barre de touches est la nôtre.
    view.inputAccessoryView = nil
    view.contentInsetAdjustmentBehavior = .never
    view.keyboardDismissMode = .interactive
    view.accessibilityIdentifier = "terminal"
    link.view = view
    paint(view)
    context.coordinator.scheme = scheme
    return view
  }

  func updateUIView(_ view: TerminalView, context: Context) {
    if view.font.pointSize != fontSize { view.font = Self.font(fontSize) }
    if context.coordinator.scheme != scheme {
      context.coordinator.scheme = scheme
      paint(view)
      link.sendTheme()
    }
  }

  static func font(_ size: CGFloat) -> UIFont { .monospacedSystemFont(ofSize: size, weight: .regular) }

  private func paint(_ view: TerminalView) {
    let dark = scheme == .dark
    view.installColors((dark ? Self.dark : Self.light).map(Self.color))
    view.nativeBackgroundColor = UIColor(hex: dark ? 0x15191D : 0xFCFDFE)
    view.nativeForegroundColor = UIColor(hex: dark ? 0xDFE4E9 : 0x1B2128)
    view.caretColor = UIColor(hex: dark ? 0xA6C3DE : 0x2F5070)
    view.selectedTextBackgroundColor = UIColor(hex: dark ? 0x34475A : 0xCFDBE6)
    view.backgroundColor = view.nativeBackgroundColor
  }

  private static func color(_ hex: Int) -> SwiftTerm.Color {
    SwiftTerm.Color(red8: UInt16(hex >> 16 & 0xFF), green8: UInt16(hex >> 8 & 0xFF), blue8: UInt16(hex & 0xFF))
  }

  /// Mêmes couleurs que le terminal du Mac (`features/terminal/palette.ts`), lisibles sur chaque fond.
  private static let light = [
    0x1B2128, 0xAE3029, 0x1F7550, 0x8A5A00, 0x2A5D9C, 0x8A3D84, 0x116D7D, 0x66707B,
    0x6A7480, 0xC23A32, 0x237C56, 0x8F6000, 0x316BB0, 0x994893, 0x157586, 0x3A434D,
  ]
  private static let dark = [
    0x2A3138, 0xF08B83, 0x6FC79D, 0xDCAC54, 0x84B1E6, 0xD29BCD, 0x6CC3D0, 0xC9D0D7,
    0x87919C, 0xF7A49D, 0x8BD8B2, 0xEAC078, 0xA2C6F0, 0xE0B3DC, 0x8DD6E1, 0xF3F5F7,
  ]

  final class Coordinator: NSObject, @preconcurrency TerminalViewDelegate {
    let link: TerminalLink
    var scheme = ColorScheme.light
    init(_ link: TerminalLink) { self.link = link }

    func sizeChanged(source: TerminalView, newCols: Int, newRows: Int) { link.resized(newCols, newRows) }
    func setTerminalTitle(source: TerminalView, title: String) { link.title = title }
    func hostCurrentDirectoryUpdate(source: TerminalView, directory: String?) {}
    func send(source: TerminalView, data: ArraySlice<UInt8>) { link.type(Array(data)) }
    func scrolled(source: TerminalView, position: Double) {}
    func requestOpenLink(source: TerminalView, link: String, params: [String: String]) {
      // Le texte d'un terminal vient de l'extérieur : le web, et rien d'autre.
      if let url = URL(string: link), ["https", "http"].contains(url.scheme?.lowercased()) { UIApplication.shared.open(url) }
    }
    func bell(source: TerminalView) { Haptics.warning() }
    func clipboardCopy(source: TerminalView, content: Data) {
      if let text = String(data: content, encoding: .utf8) { UIPasteboard.general.string = text }
    }
    func rangeChanged(source: TerminalView, startY: Int, endY: Int) {}
  }
}
