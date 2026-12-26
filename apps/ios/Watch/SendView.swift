import RelayKit
import SwiftUI

/// Ce qui va partir, avec quelques secondes pour l'arrêter, puis son sort. Rien n'est à toucher quand
/// tout va bien.
struct SendView: View {
  @Environment(WristModel.self) private var model
  @Environment(\.dismiss) private var dismiss
  @Environment(\.accessibilityVoiceOverEnabled) private var voiceOver
  var parcel: WristParcel
  @State private var left = 3

  var body: some View {
    let stage = model.stage(of: parcel)
    ScrollView {
      // Le geste d'abord, le texte ensuite : sur le plus petit écran, « Annuler » reste visible.
      VStack(alignment: .leading, spacing: 8) {
        switch stage {
        case nil:
          // VoiceOver lit plus lentement que le compte à rebours : rien ne part sans un geste.
          action(voiceOver ? "Annuler" : "Annuler · \(left)\u{a0}s") { dismiss() }
          message
          action("Envoyer", prominent: true) { model.send(parcel) }
        case .sending?:
          HStack(spacing: 8) {
            ProgressView().fixedSize()
            Text("Envoi")
          }
          message
        case .waiting?:
          Warning(text: "Attend l’iPhone", symbol: "iphone.slash")
          if model.canCancel(parcel) {
            action("Annuler l’envoi") {
              model.cancel(parcel)
              dismiss()
            }
          }
          message
          Text("Partira dès qu’il sera joignable").font(.footnote).foregroundStyle(Ink.soft)
        case .done(let outcome)?:
          Label(outcome.words, systemImage: outcome.delivered ? "checkmark.circle.fill" : "exclamationmark.triangle.fill")
            .font(.body.weight(.semibold)).foregroundStyle(outcome.delivered ? Ink.ok : Ink.warn)
          if case .notSent = outcome { action("Réessayer", prominent: true) { model.send(parcel) } }
          message
          if !outcome.delivered {
            action("Effacer") {
              model.forget(parcel)
              dismiss()
            }
          }
        }
      }
      .frame(maxWidth: .infinity, alignment: .leading)
    }
    .task(id: voiceOver) {
      guard model.stage(of: parcel) == nil, !voiceOver, model.demo == nil else { return }
      while left > 0 {
        try? await Task.sleep(for: .seconds(1))
        if Task.isCancelled || model.stage(of: parcel) != nil { return }
        left -= 1
      }
      model.send(parcel)
    }
    .task(id: stage) {
      guard case .done(let outcome)? = stage, outcome.delivered else { return }
      try? await Task.sleep(for: .seconds(1.5))
      if !Task.isCancelled { dismiss() }
    }
  }

  private var message: some View {
    VStack(alignment: .leading, spacing: 2) {
      Text(parcel.label).font(.body.weight(.medium))
      Text(model.session(parcel.session)?.name ?? "").font(.footnote).foregroundStyle(Ink.soft)
    }
  }

  private func action(_ title: String, prominent: Bool = false, run: @escaping () -> Void) -> some View {
    Button(action: run) { Text(title).monospacedDigit() }
      .buttonSizing(.flexible)
      .tint(prominent ? Ink.action : nil)
  }
}
