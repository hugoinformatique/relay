import RelayKit
import SwiftTerm
import SwiftUI

struct TerminalScreen: View {
  @Environment(ServerStore.self) private var store
  var session: Session
  @State private var link: TerminalLink?
  @AppStorage("terminalFont") private var fontSize = 12.0
  @State private var pinchedFrom: Double?

  var body: some View {
    ZStack {
      if let link {
        TerminalCanvas(link: link, fontSize: fontSize)
          .padding(.horizontal, 8).padding(.top, 4)
          .simultaneousGesture(pinch)
          .overlay(alignment: .top) { status(link) }
          .safeAreaBar(edge: .bottom, spacing: 0) { KeyBar(link: link) }
          .task { await link.run() }
      }
    }
    .frame(maxWidth: .infinity, maxHeight: .infinity)
    .background(SwiftUI.Color(uiColor: Ink.terminalBack))
    .onAppear { if link == nil { link = TerminalLink(session.id, api: store.api) } }
  }

  /// Écarter les doigts agrandit le texte, un cran à la fois.
  private var pinch: some Gesture {
    MagnifyGesture().onChanged { value in
      let start = pinchedFrom ?? fontSize
      pinchedFrom = start
      let size = min(22, max(8, (start * value.magnification).rounded()))
      if size != fontSize {
        fontSize = size
        Haptics.tick()
      }
    }
    .onEnded { _ in pinchedFrom = nil }
  }

  @ViewBuilder private func status(_ link: TerminalLink) -> some View {
    Group {
      switch link.state {
      case .connecting: note("Ouverture du terminal", nil, nil)
      case .lost(let failure): note(failure.what, failure.isFinal ? failure.fix : "Relay réessaie tout seul", nil)
      case .ended: note("Session terminée", nil, nil)
      case .live: if link.isForeign { note("Affiché à la taille d’un autre écran", nil, ("Adapter ici", { link.claim() })) }
      }
    }
    .padding(12)
    .transition(.move(edge: .top).combined(with: .opacity))
    .animation(.snappy, value: link.state)
  }

  private func note(_ title: String, _ detail: String?, _ action: (String, () -> Void)?) -> some View {
    HStack(spacing: 12) {
      VStack(alignment: .leading, spacing: 1) {
        Text(title).font(.subheadline.weight(.semibold))
        if let detail { Text(detail).font(.caption).foregroundStyle(Ink.soft) }
      }
      if let action { Button(action.0, action: action.1).buttonStyle(.bordered).controlSize(.small) }
    }
    .padding(.horizontal, 16).padding(.vertical, 10)
    .glassEffect(.regular, in: .capsule)
  }
}

/// Les touches que le clavier d'un iPhone n'a pas.
private struct KeyBar: View {
  var link: TerminalLink
  @State private var isControl = false

  var body: some View {
    GlassEffectContainer(spacing: 6) {
      HStack(spacing: 6) {
        ScrollView(.horizontal, showsIndicators: false) {
          HStack(spacing: 2) {
            key("esc", "Échap") { link.type(EscapeSequences.cmdEsc) }
            key("tab", "Tabulation") { link.type(EscapeSequences.cmdTab) }
            Button("ctrl") {
              Haptics.tick()
              isControl.toggle()
              link.view?.controlModifier = isControl
              _ = link.view?.becomeFirstResponder()
            }
            .buttonStyle(KeyStyle(isOn: isControl)).accessibilityLabel("Contrôle").accessibilityAddTraits(isControl ? .isSelected : [])
            key("⌃C", "Contrôle C, arrêter") { link.type([3]) }
            ForEach(["/", "|", "-", "~", "*", "$"], id: \.self) { sign in key(sign, sign) { link.type(Array(sign.utf8)) } }
          }
          .padding(.horizontal, 6)
        }
        .scrollBounceBehavior(.basedOnSize)
        .frame(height: 46)
        .glassEffect(.regular, in: .capsule)
        ArrowPad { link.type(arrow($0)) }
        Menu {
          PasteAction { link.paste($0) }
          Button("Page précédente", systemImage: "arrow.up.to.line") { link.type(EscapeSequences.cmdPageUp) }
          Button("Page suivante", systemImage: "arrow.down.to.line") { link.type(EscapeSequences.cmdPageDown) }
          Button("Fermer ou ouvrir le clavier", systemImage: "keyboard") { toggleKeyboard() }
        } label: { Image(systemName: "ellipsis").font(.body.weight(.semibold)).frame(width: 46, height: 46).contentShape(.circle) }
          .glassEffect(.regular.interactive(), in: .circle)
          .accessibilityLabel("Plus de touches")
      }
    }
    .padding(.horizontal, 10).padding(.vertical, 6)
    .onReceive(NotificationCenter.default.publisher(for: .terminalViewControlModifierReset).receive(on: RunLoop.main)) { _ in isControl = false }
  }

  private func key(_ text: String, _ label: String, _ run: @escaping () -> Void) -> some View {
    Button(text) {
      Haptics.tick()
      run()
    }
    .buttonStyle(KeyStyle(isOn: false)).accessibilityLabel(label)
  }

  private func arrow(_ side: ArrowPad.Side) -> [UInt8] {
    let app = link.view?.getTerminal().applicationCursor == true
    return switch side {
    case .up: app ? EscapeSequences.moveUpApp : EscapeSequences.moveUpNormal
    case .down: app ? EscapeSequences.moveDownApp : EscapeSequences.moveDownNormal
    case .left: app ? EscapeSequences.moveLeftApp : EscapeSequences.moveLeftNormal
    case .right: app ? EscapeSequences.moveRightApp : EscapeSequences.moveRightNormal
    }
  }

  private func toggleKeyboard() {
    guard let view = link.view else { return }
    if view.isFirstResponder { _ = view.resignFirstResponder() } else { _ = view.becomeFirstResponder() }
  }
}

private struct PasteAction: View {
  var paste: (String) -> Void
  var body: some View {
    Button("Coller", systemImage: "doc.on.clipboard") { if let text = UIPasteboard.general.string { paste(text) } }.disabled(!UIPasteboard.general.hasStrings)
  }
}

private struct KeyStyle: ButtonStyle {
  var isOn: Bool
  func makeBody(configuration: Configuration) -> some View {
    configuration.label
      .font(.callout.monospaced().weight(.medium))
      .foregroundStyle(isOn ? Ink.card : .primary)
      .frame(minWidth: 40, minHeight: 38).padding(.horizontal, 4)
      .background(isOn ? Ink.accent : configuration.isPressed ? SwiftUI.Color.primary.opacity(0.12) : .clear, in: .capsule)
      .contentShape(.rect)
  }
}

/// Les quatre flèches sous un seul doigt : on glisse, chaque cran déplace le curseur, et l'on garde le
/// doigt posé pour répéter.
private struct ArrowPad: View {
  enum Side: CaseIterable { case up, down, left, right }
  var move: (Side) -> Void
  @State private var pull = CGSize.zero
  @State private var side: Side?
  @State private var repeating: Task<Void, Never>?

  var body: some View {
    ZStack {
      ForEach(Side.allCases, id: \.self) { item in
        Image(systemName: symbol(item)).font(.system(size: 9, weight: .bold)).foregroundStyle(side == item ? Ink.accent : Ink.soft).offset(place(item))
      }
      Circle().fill(Ink.accent).frame(width: 12, height: 12).offset(x: pull.width, y: pull.height)
    }
    .frame(width: 46, height: 46)
    .contentShape(.circle)
    .glassEffect(.regular.interactive(), in: .circle)
    .gesture(
      DragGesture(minimumDistance: 0)
        .onChanged { drag($0.translation) }
        .onEnded { value in
          if side == nil, abs(value.translation.width) < 4, abs(value.translation.height) < 4 { tap(at: value.location) }
          stop()
        })
    .accessibilityElement(children: .ignore)
    .accessibilityLabel("Flèches")
    .accessibilityAction(named: "Haut") { move(.up) }
    .accessibilityAction(named: "Bas") { move(.down) }
    .accessibilityAction(named: "Gauche") { move(.left) }
    .accessibilityAction(named: "Droite") { move(.right) }
  }

  private func symbol(_ side: Side) -> String {
    switch side { case .up: "chevron.up"; case .down: "chevron.down"; case .left: "chevron.left"; case .right: "chevron.right" }
  }
  private func place(_ side: Side) -> CGSize {
    switch side {
    case .up: CGSize(width: 0, height: -15)
    case .down: CGSize(width: 0, height: 15)
    case .left: CGSize(width: -15, height: 0)
    case .right: CGSize(width: 15, height: 0)
    }
  }

  private func drag(_ shift: CGSize) {
    let length = max(1, hypot(shift.width, shift.height))
    let reach = min(length, 9) / length
    pull = CGSize(width: shift.width * reach, height: shift.height * reach)
    let next: Side? = length < 12 ? nil : abs(shift.width) > abs(shift.height) ? (shift.width > 0 ? .right : .left) : (shift.height > 0 ? .down : .up)
    guard next != side else { return }
    side = next
    repeating?.cancel()
    guard let next else { return }
    step(next)
    repeating = Task {
      try? await Task.sleep(for: .milliseconds(380))
      while !Task.isCancelled {
        step(next)
        try? await Task.sleep(for: .milliseconds(70))
      }
    }
  }

  private func tap(at point: CGPoint) {
    let (x, y) = (point.x - 23, point.y - 23)
    guard hypot(x, y) > 6 else { return }
    step(abs(x) > abs(y) ? (x > 0 ? .right : .left) : (y > 0 ? .down : .up))
  }

  private func step(_ side: Side) {
    Haptics.tick()
    move(side)
  }

  private func stop() {
    repeating?.cancel()
    (repeating, side) = (nil, nil)
    withAnimation(.snappy(duration: 0.2)) { pull = .zero }
  }
}
