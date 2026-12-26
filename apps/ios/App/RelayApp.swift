import RelayKit
import SwiftUI

@main
struct RelayApp: App {
  @UIApplicationDelegateAdaptor(AppDelegate.self) private var delegate
  @Environment(\.scenePhase) private var phase
  private let model = AppModel.shared

  var body: some Scene {
    WindowGroup {
      RootView()
        .environment(model)
        .tint(Ink.accent)
        .onOpenURL { model.receive($0) }
        .onReceive(NotificationCenter.default.publisher(for: Place.pendingName).receive(on: RunLoop.main)) { _ in model.takePending() }
    }
    .onChange(of: phase, initial: true) { _, phase in
      switch phase {
      case .active:
        model.store?.start()
        model.takePending()
      case .background:
        model.store?.stop()
        // Siri apprend les noms des sessions ouvertes.
        RelayShortcuts.updateAppShortcutParameters()
        if Choice.isOn(LockChoice.key, default: false) { model.isLocked = true }
      default: break
      }
    }
  }
}
