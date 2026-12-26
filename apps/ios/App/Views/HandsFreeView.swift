import RelayKit
import SwiftUI

/// Parler à un agent sans regarder : un grand repère dit où l'on en est, et le dernier texte entendu ou dit.
struct HandsFreeView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @Environment(\.scenePhase) private var scene
  @Environment(\.dismiss) private var dismiss
  @Environment(\.openURL) private var openURL
  var hands: HandsFree
  @State private var isSetting = false
  @State private var hasRun = false

  private var talk: Talk { hands.talk }
  private var session: Session? { store.session(hands.session) }
  private var tool: String { session?.kind.toolName ?? "L’agent" }
  private var ask: Ask? {
    guard case .screen(let request) = talk.phase, let session else { return nil }
    return Ask(session: session, request: request)
  }

  var body: some View {
    VStack(spacing: 0) {
      Text(session?.name ?? "").font(.headline).lineLimit(1).padding(.horizontal, 24).padding(.vertical, 16)
      GeometryReader { box in
        ScrollView {
          VStack(spacing: 24) {
            // Seul le repère s'anime : deux titres en fondu se liraient l'un sur l'autre.
            mark.animation(.snappy, value: talk.phase)
            VStack(spacing: 6) {
              Text(title).font(.title.weight(.semibold)).accessibilityAddTraits(.isHeader)
              if let hint { Text(hint).font(.subheadline).foregroundStyle(Ink.soft) }
            }
            .multilineTextAlignment(.center)
            below
          }
          .padding(.horizontal, 20).padding(.vertical, 12)
          .frame(maxWidth: .infinity, minHeight: box.size.height)
        }
        .scrollBounceBehavior(.basedOnSize)
      }
      Button { dismiss() } label: { Text("Terminer").font(.body.weight(.semibold)).frame(maxWidth: .infinity) }
        .buttonStyle(.glass).controlSize(.extraLarge)
        .padding(.horizontal, 20).padding(.vertical, 12)
    }
    .background(Ink.page)
    .onAppear { hands.start() }
    .onDisappear { hands.stop() }
    .onChange(of: scene) { if scene == .background { hands.away() } else if scene == .active { hands.back() } }
    // « Stop » dit à voix haute ferme l'écran.
    .onChange(of: talk.phase) { if talk.phase != .off { hasRun = true } else if hasRun { dismiss() } }
    .sheet(isPresented: $isSetting, onDismiss: { talk.start() }) {
      NavigationStack {
        VoiceView().toolbar { ToolbarItem(placement: .cancellationAction) { Button("Fermer", systemImage: "xmark") { isSetting = false } } }
      }
      .environment(model).environment(store).tint(Ink.accent)
    }
  }

  // MARK: Repère

  private var isAsking: Bool { ask != nil }

  private var mark: some View {
    let size: CGFloat = isAsking ? 72 : 184
    return Button { talk.tap() } label: {
      HandsFreeMark(phase: talk.phase, level: hands.level, size: size)
        .frame(width: size * 1.3, height: size * 1.3)
        .contentShape(.circle)
    }
    // Sans `disabled` : il délaverait la goutte aux étapes où le toucher ne fait rien.
    .buttonStyle(.plain)
    .accessibilityRemoveTraits(action == nil ? .isButton : [])
    .accessibilityLabel(action ?? title)
  }

  /// Ce que fait un toucher sur le repère.
  private var action: String? {
    switch talk.phase {
    case .listening: "J’ai fini de parler"
    case .speaking: "Interrompre et parler"
    case .paused: "Reprendre"
    case .failed: "Réessayer"
    case .off, .starting, .sending, .waiting, .screen, .unset: nil
    }
  }

  private var title: String {
    switch talk.phase {
    case .off, .starting: "Ouverture du micro"
    case .listening: "Relay écoute"
    case .sending: "Envoi"
    case .waiting: "\(tool) travaille"
    case .speaking: "Relay parle"
    case .screen: "À vous de décider"
    case .paused: "En pause"
    case .unset(let failure), .failed(let failure): failure.what
    }
  }

  private var hint: String? {
    switch talk.phase {
    case .listening: "Parlez, puis marquez une pause. «\u{a0}Stop\u{a0}» pour quitter"
    case .waiting: "Gardez Relay ouvert pour entendre la réponse"
    case .speaking: "Touchez la goutte pour interrompre"
    case .screen: "La voix n’autorise rien : répondez à l’écran"
    case .paused: "Touchez la goutte pour reprendre"
    case .unset(let failure): failure.fix
    case .failed(let failure): "\(failure.fix) Touchez la goutte pour réessayer."
    case .off, .starting, .sending: nil
    }
  }

  // MARK: Sous le repère

  @ViewBuilder private var below: some View {
    if let ask {
      AskCard(ask: ask, showsSession: false).id(ask.id)
    } else if case .unset(let failure) = talk.phase {
      VStack(spacing: 10) {
        Button { isSetting = true } label: { Text("Régler la dictée").font(.body.weight(.semibold)) }.prominent().controlSize(.large)
        if failure.code.hasSuffix("denied") {
          Button("Ouvrir les réglages d’iOS") { if let url = URL(string: UIApplication.openSettingsURLString) { openURL(url) } }
        }
      }
    } else if let last = talk.last {
      Text(last.text)
        .font(.title3)
        .padding(18)
        .frame(maxWidth: .infinity, alignment: last.isMine ? .trailing : .leading)
        .background(last.isMine ? Ink.accent.opacity(0.15) : Ink.card, in: .rect(cornerRadius: 24))
        .accessibilityLabel(last.isMine ? "Vous : \(last.text)" : "Relay : \(last.text)")
    }
  }
}

/// La goutte de Relay en grand, une allure par étape.
private struct HandsFreeMark: View {
  @Environment(\.accessibilityReduceMotion) private var still
  var phase: Talk.Phase
  var level: Double
  var size: CGFloat

  var body: some View {
    ZStack {
      switch phase {
      case .waiting: LivingDrop(size: size)
      case .screen: DropMark(mood: .asking, size: size)
      case .failed, .unset: DropMark(mood: .limited, size: size)
      case .paused: DropShape().stroke(Ink.soft, lineWidth: size * 0.03).frame(width: size, height: size)
      case .listening:
        // Le halo suit la voix : on voit qu'elle arrive.
        DropShape().fill(Ink.water.opacity(0.2)).frame(width: size, height: size).scaleEffect(1 + (still ? 0 : level * 0.28))
        symbol("mic.fill", Ink.water)
      case .speaking: symbol("speaker.wave.2.fill", Ink.accent)
      case .sending: symbol("arrow.up", Ink.accent)
      case .off, .starting: symbol("mic.fill", Ink.soft)
      }
    }
    .animation(.easeOut(duration: 0.12), value: level)
    .accessibilityHidden(true)
  }

  private func symbol(_ name: String, _ color: Color) -> some View {
    DropShape().fill(color.gradient).frame(width: size, height: size)
      .overlay {
        Image(systemName: name).font(.system(size: size * 0.24, weight: .semibold)).foregroundStyle(Ink.card).offset(y: size * 0.12)
          .contentTransition(.symbolEffect(.replace))
      }
  }
}
