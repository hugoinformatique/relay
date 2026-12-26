import RelayKit
import SwiftUI

@main
struct RelayWatchApp: App {
  @Environment(\.scenePhase) private var phase
  @State private var model = WristModel()

  var body: some Scene {
    WindowGroup {
      HomeView()
        .environment(model)
        .tint(Ink.accent)
    }
    .onChange(of: phase, initial: true) { _, phase in
      if phase == .active { model.refresh() }
    }
  }
}
