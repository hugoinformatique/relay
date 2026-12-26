import RelayKit
import SwiftUI

/// La dernière réponse, à la couronne ; la demande en attente au-dessus.
struct SessionScreen: View {
  @Environment(WristModel.self) private var model
  var id: String

  var body: some View {
    if let session = model.session(id) {
      ScrollView {
        VStack(alignment: .leading, spacing: 10) {
          HStack(spacing: 6) {
            Mark(mood: session.mood)
            Text(session.name).font(.headline)
          }
          .accessibilityElement(children: .combine)
          .accessibilityValue(session.mood?.words ?? "au repos")
          // Sous une demande, la goutte ambre suffit : la place va aux réponses.
          if session.ask == nil { Text(session.mood?.words ?? "au repos").font(.footnote).foregroundStyle(session.mood?.tint ?? Ink.soft) }
          if let ask = session.ask { Demand(ask: ask, session: session) }
          if !session.reply.isEmpty, session.ask == nil || session.reply != session.ask?.title {
            Text(session.reply).font(.body)
          }
          MicButton(session: session)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
      }
    } else {
      Text("Cette session n’est plus là").foregroundStyle(Ink.soft)
    }
  }
}

private struct Demand: View {
  @Environment(WristModel.self) private var model
  var ask: WristAsk
  var session: WristSession

  var body: some View {
    VStack(alignment: .leading, spacing: 8) {
      Text(ask.title).font(.body.weight(.semibold))
      if let subject = ask.subject {
        Text(subject).font(.system(.footnote, design: .monospaced))
          .padding(8).frame(maxWidth: .infinity, alignment: .leading)
          .background(Ink.sunken, in: .rect(cornerRadius: 10))
      }
      ForEach(ask.replies) { reply in
        Button { model.compose(reply, to: ask, of: session) } label: {
          Text(reply.label).font(.body.weight(.semibold)).multilineTextAlignment(.center).frame(maxWidth: .infinity)
        }
        .buttonSizing(.flexible)
        .tint(reply.allows ? Ink.accent : Ink.danger)
      }
      if ask.onPhone { Label("Sur l’iPhone", systemImage: "iphone").font(.body.weight(.semibold)).foregroundStyle(Ink.warn) }
    }
  }
}
