import AppIntents
import SwiftUI
import WidgetKit

/// Un bouton pour le centre de contrôle, l'écran verrouillé ou le bouton Action.
struct NewSessionControl: ControlWidget {
  var body: some ControlWidgetConfiguration {
    StaticControlConfiguration(kind: "new-session") {
      ControlWidgetButton(action: StartSessionIntent()) { Label("Nouvelle session", systemImage: "drop.fill") }
    }
    .displayName("Nouvelle session")
    .description("Confie une tâche à un agent.")
  }
}
