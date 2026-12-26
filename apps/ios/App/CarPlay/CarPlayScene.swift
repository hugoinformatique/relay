import CarPlay
import RelayKit
import UIKit

// Compilé toujours, branché seulement avec RELAY_CARPLAY = 1 (Config/Relay.xcconfig) : sans lui, l'app ne
// déclare pas de scène et personne n'appelle ce délégué.

final class CarPlaySceneDelegate: UIResponder, CPTemplateApplicationSceneDelegate {
  private var car: CarScreen?

  func templateApplicationScene(_ scene: CPTemplateApplicationScene, didConnect controller: CPInterfaceController) {
    car = CarScreen(controller)
  }

  func templateApplicationScene(_ scene: CPTemplateApplicationScene, didDisconnectInterfaceController controller: CPInterfaceController) {
    car?.disconnect()
    car = nil
  }

  func sceneDidEnterBackground(_ scene: UIScene) { car?.hands?.away() }

  func sceneWillEnterForeground(_ scene: UIScene) { car?.hands?.back() }
}

/// La liste des conversations, et par-dessus l'écran vocal de celle qu'on a choisie. Ce qui s'y dit est
/// décidé dans RelayKit (`Car`) ; la boucle est celle de l'iPhone (`HandsFree`).
private final class CarScreen {
  private let controller: CPInterfaceController
  private let root = CPListTemplate(title: "Relay", sections: [])
  private(set) var hands: HandsFree?
  private var voice: CPVoiceControlTemplate?
  private var shown: Car.List?
  private var reading: Task<Void, Never>?
  private var following: Task<Void, Never>?

  init(_ controller: CPInterfaceController) {
    self.controller = controller
    show(list())
    controller.setRootTemplate(root, animated: false, completion: nil)
    reading = Task { [weak self] in
      while !Task.isCancelled {
        await self?.refresh()
        try? await Task.sleep(for: .seconds(5))
      }
    }
  }

  func disconnect() {
    reading?.cancel()
    following?.cancel()
    hands?.stop()
    hands = nil
  }

  // MARK: Liste

  private var isLocked: Bool { Choice.isOn(LockChoice.key, default: false) }

  private func list() -> Car.List {
    let store = AppModel.shared.store
    return Car.list(locked: isLocked, hasServer: store != nil, sessions: store?.sessions, failure: store?.failures[.sessions])
  }

  /// L'app iPhone n'est peut-être pas ouverte, ou rangée : la voiture relit elle-même.
  private func refresh() async {
    if isLocked { hands?.stop() } else if hands == nil { await AppModel.shared.store?.read(.sessions) }
    show(list())
  }

  private func show(_ list: Car.List) {
    guard list != shown else { return }
    shown = list
    switch list {
    case .notice(let notice):
      root.emptyViewTitleVariants = [notice.title]
      root.emptyViewSubtitleVariants = [notice.hint]
      root.updateSections([])
    case .conversations(let lines):
      root.updateSections([CPListSection(items: lines.map(item))])
    }
  }

  private func item(_ line: Car.Line) -> CPListItem {
    let item = CPListItem(text: line.name, detailText: line.detail)
    item.handler = { [weak self] _, done in
      self?.talk(to: line.id)
      done()
    }
    return item
  }

  // MARK: Conversation

  private func talk(to id: String) {
    guard hands == nil, !isLocked, let store = AppModel.shared.store, let session = store.session(id) else { return }
    let hands = HandsFree(session, store: store)
    self.hands = hands
    hands.start()
    let tool = session.kind.toolName
    following = Task { [weak self] in
      for await phase in Observations({ hands.talk.phase }) {
        guard let self, !Task.isCancelled else { return }
        switch Car.step(phase) {
        case .opening: break
        case .show(let state): await show(state, tool: tool)
        // Arrêtée d'ici, à la voix, ou parce que l'iPhone a repris le micro.
        case .over: return await end()
        case .trouble(let notice): return await end(notice)
        }
      }
    }
  }

  private func show(_ state: Car.State, tool: String) async {
    if let voice { return voice.activateVoiceControlState(withIdentifier: state.rawValue) }
    let template = CPVoiceControlTemplate(voiceControlStates: Car.State.allCases.map { self.voiceState($0, tool: tool) })
    voice = template
    // Le micro ne reste pas ouvert sans son écran : CarPlay l'exige.
    guard (try? await controller.presentTemplate(template, animated: true)) == true else {
      hands?.stop()
      return
    }
    template.activateVoiceControlState(withIdentifier: state.rawValue)
  }

  private func end(_ notice: Car.Notice? = nil) async {
    hands?.stop()
    hands = nil
    if voice != nil {
      voice = nil
      _ = try? await controller.dismissTemplate(animated: true)
    }
    guard let notice else { return }
    let close = CPAlertAction(title: "Fermer", style: .cancel) { [weak self] _ in self?.controller.dismissTemplate(animated: true, completion: nil) }
    let alert = CPAlertTemplate(titleVariants: ["\(notice.title). \(notice.hint)", notice.title], actions: [close])
    _ = try? await controller.presentTemplate(alert, animated: true)
  }

  private func voiceState(_ state: Car.State, tool: String) -> CPVoiceControlState {
    let symbol = switch state {
    case .listening: "mic.fill"
    case .working: "ellipsis"
    case .speaking: "speaker.wave.2.fill"
    case .paused: "pause.fill"
    case .decide: "iphone"
    }
    let image = UIImage(systemName: symbol, withConfiguration: UIImage.SymbolConfiguration(pointSize: 96))
    let shown = CPVoiceControlState(identifier: state.rawValue, titleVariants: [state.title(tool: tool)], image: image, repeats: false)
    // Avant iOS 26.4, cette catégorie d'app n'existe pas dans CarPlay.
    if #available(iOS 26.4, *) {
      var buttons = [button("Arrêter", "xmark") { [weak self] in self?.hands?.stop() }]
      if let action = state.action {
        buttons.insert(button(action, state == .speaking ? "hand.raised.fill" : state == .paused ? "mic.fill" : "checkmark") { [weak self] in self?.hands?.talk.tap() }, at: 0)
      }
      shown.actionButtons = buttons
    }
    return shown
  }

  private func button(_ title: String, _ symbol: String, _ action: @escaping () -> Void) -> CPButton {
    let button = CPButton(image: UIImage(systemName: symbol) ?? UIImage()) { _ in action() }
    button.title = title
    return button
  }
}
