import MerjaKit
import SwiftUI

/// Prend la place du champ pendant la dictée : abandonner, l'onde, terminer.
struct DictationBar: View {
  var dictation: Dictation
  var glass: Namespace.ID
  var finish: () -> Void
  var retry: () -> Void

  var body: some View {
    HStack(spacing: 8) {
      round(tr("Abandonner la dictée"), "xmark", nil, "join") { dictation.cancel() }
      middle
        .frame(maxWidth: .infinity, minHeight: 50)
        .padding(.horizontal, 18)
        .glassEffect(.regular, in: .rect(cornerRadius: 25))
        .glassEffectID("field", in: glass)
      switch dictation.step {
      case .recording: round(tr("Terminer la dictée"), "checkmark", Ink.accent, "action", finish)
      case .failed: round(tr("Réessayer"), "arrow.clockwise", Ink.accent, "action", retry)
      default: EmptyView()
      }
    }
  }

  @ViewBuilder private var middle: some View {
    switch dictation.step {
    case .recording(let since):
      HStack(spacing: 12) {
        if dictation.isSilent { Text(tr("Le micro n’entend rien")).font(.subheadline).lineLimit(1) }
        Wave(levels: dictation.levels)
        Text(since, style: .timer).environment(\.locale, Tongue.current.locale).font(.subheadline).monospacedDigit().foregroundStyle(Ink.soft).frame(width: 44, alignment: .trailing)
      }
      .accessibilityElement(children: .combine)
      .accessibilityLabel(dictation.isSilent ? tr("Le micro n’entend rien") : tr("Enregistrement en cours"))
    case .failed: Text(tr("Votre dictée est gardée")).font(.subheadline).foregroundStyle(Ink.soft).frame(maxWidth: .infinity, alignment: .leading)
    default:
      HStack(spacing: 10) {
        ProgressView()
        Text(dictation.step == .asking ? tr("Ouverture du micro") : tr("Transcription en cours")).font(.subheadline).foregroundStyle(Ink.soft)
        Spacer(minLength: 0)
      }
      .accessibilityElement(children: .combine)
    }
  }

  private func round(_ label: String, _ symbol: String, _ tint: Color?, _ id: String, _ run: @escaping () -> Void) -> some View {
    Button(action: run) { Image(systemName: symbol).font(.body.weight(.bold)).foregroundStyle(tint == nil ? Color.primary : Ink.card).frame(width: 50, height: 50) }
      .glassEffect(.regular.tint(tint).interactive(), in: .circle)
      .glassEffectID(id, in: glass)
      .glassEffectTransition(.matchedGeometry)
      .buttonStyle(.plain)
      .accessibilityLabel(label)
  }
}

/// L'onde de la vraie voix, la plus récente à droite. Plate, elle dit que le micro n'entend rien.
private struct Wave: View {
  var levels: [Double]

  var body: some View {
    Canvas { context, size in
      let bar = 3.0, step = 6.0
      for (index, level) in levels.reversed().enumerated() {
        let x = size.width - Double(index) * step - bar
        guard x >= 0 else { break }
        let tall = max(bar, level * size.height)
        let shape = Path(roundedRect: CGRect(x: x, y: (size.height - tall) / 2, width: bar, height: tall), cornerRadius: bar / 2)
        context.opacity = min(1, x / 40 + 0.15)
        context.fill(shape, with: .color(Ink.accent))
      }
    }
    .frame(height: 26)
    .accessibilityHidden(true)
  }
}
