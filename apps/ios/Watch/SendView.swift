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
      VStack(alignment: .leading, spacing: 10) {
        Text(model.session(parcel.session)?.name ?? "").font(.footnote).foregroundStyle(Ink.soft)
        Text(parcel.label).font(.title3.weight(.medium))
        switch stage {
        case nil:
          // VoiceOver lit plus lentement que le compte à rebours : rien ne part sans un geste.
          if !voiceOver { Text("Envoi dans \(left)\u{a0}s").font(.footnote.monospacedDigit()).foregroundStyle(Ink.soft) }
          action("Annuler") { dismiss() }
          action("Envoyer", prominent: true) { model.send(parcel) }
        case .sending?:
          HStack(spacing: 8) {
            ProgressView().fixedSize()
            Text("Envoi")
          }
        case .waiting?:
          Warning(text: "Partira dès que l’iPhone sera joignable", symbol: "iphone.slash")
          if model.canCancel(parcel) {
            action("Annuler l’envoi") {
              model.cancel(parcel)
              dismiss()
            }
          }
        case .done(let outcome)?:
          Label(outcome.words, systemImage: outcome.delivered ? "checkmark.circle.fill" : "exclamationmark.triangle.fill")
            .font(.body.weight(.semibold)).foregroundStyle(outcome.delivered ? Ink.ok : Ink.warn)
          if case .notSent = outcome { action("Réessayer", prominent: true) { model.send(parcel) } }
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

  private func action(_ title: String, prominent: Bool = false, run: @escaping () -> Void) -> some View {
    Button(action: run) { Text(title).frame(maxWidth: .infinity) }
      .tint(prominent ? Ink.action : nil)
  }
}
