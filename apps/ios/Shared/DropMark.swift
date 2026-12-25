import RelayKit
import SwiftUI

/// L'état d'une session en une goutte. Pleine et bleue : au travail. Ambre : elle vous attend.
struct DropMark: View {
  var mood: LiveMood
  var count = 1
  var size: CGFloat = 20

  var body: some View {
    ZStack {
      switch mood {
      case .asking:
        DropShape().fill(Ink.warn.gradient)
        Text("?").font(.system(size: size * 0.52, weight: .heavy, design: .rounded)).foregroundStyle(Ink.card).offset(y: size * 0.1)
      case .working:
        DropShape().fill(Ink.water.gradient)
        if count > 1 {
          Text("\(count)").font(.system(size: size * 0.48, weight: .heavy, design: .rounded)).foregroundStyle(Ink.card)
            .contentTransition(.numericText()).offset(y: size * 0.1)
        }
      case .limited:
        DropShape().stroke(Ink.danger, style: StrokeStyle(lineWidth: size * 0.09))
        Capsule().fill(Ink.danger).frame(width: size * 0.32, height: size * 0.09).offset(y: size * 0.12)
      case .done:
        DropShape().fill(Ink.ok.opacity(0.16))
        Image(systemName: "checkmark").font(.system(size: size * 0.42, weight: .bold)).foregroundStyle(Ink.ok).offset(y: size * 0.1)
      case .unknown:
        DropShape().fill(.quaternary)
      }
    }
    .frame(width: size, height: size)
    .accessibilityHidden(true)
  }
}

nonisolated extension LiveMood {
  var words: String {
    switch self {
    case .asking: "vous attend"
    case .working: "au travail"
    case .limited: "limite atteinte"
    case .done: "a terminé"
    case .unknown: "état inconnu"
    }
  }

  var tint: Color {
    switch self {
    case .asking: Ink.warn
    case .working: Ink.water
    case .limited: Ink.danger
    case .done: Ink.ok
    case .unknown: .secondary
    }
  }
}
