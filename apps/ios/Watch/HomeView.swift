import RelayKit
import SwiftUI

/// Un geste pour parler à l'agent qui compte maintenant ; les autres sont en dessous.
struct HomeView: View {
  @Environment(WristModel.self) private var model

  var body: some View {
    @Bindable var model = model
    NavigationStack(path: $model.path) {
      ScrollViewReader { scroll in
        ScrollView {
          VStack(alignment: .leading, spacing: 8) {
            // Un message en attente le dit déjà : pas deux fois la même chose sur un petit écran.
            if model.unreachable, model.unsettled.isEmpty { Warning(text: "iPhone injoignable", symbol: "iphone.slash") }
            if let trouble = model.state?.trouble { Warning(text: trouble, symbol: "exclamationmark.triangle") }
            ForEach(model.unsettled) { PendingRow(item: $0) }
            if let sessions = model.state?.sessions, let first = sessions.first {
              Featured(session: first, lines: model.unsettled.isEmpty ? 3 : 1)
              ForEach(sessions.dropFirst()) { SessionRow(session: $0).id($0.id) }
            } else {
              Text(empty).font(.body).foregroundStyle(Ink.soft).padding(.top, 12)
            }
          }
          .frame(maxWidth: .infinity, alignment: .leading)
        }
        .task {
          if model.demo == "autres" { scroll.scrollTo(model.state?.sessions.last?.id) }
        }
      }
      .navigationTitle("Relay")
      .navigationBarTitleDisplayMode(.inline)
      .navigationDestination(for: String.self) { SessionScreen(id: $0) }
    }
    .sheet(item: $model.sheet) { SendView(parcel: $0) }
  }

  private var empty: String {
    guard let state = model.state else { return "Ouvrez Relay sur l’iPhone" }
    if state.server == nil { return "Reliez un serveur dans Relay sur l’iPhone" }
    return "Aucune session ouverte"
  }
}

/// La session la plus utile : son dernier mot, et le micro.
private struct Featured: View {
  var session: WristSession
  var lines: Int

  var body: some View {
    VStack(alignment: .leading, spacing: 8) {
      NavigationLink(value: session.id) {
        VStack(alignment: .leading, spacing: 3) {
          HStack(spacing: 6) {
            Mark(mood: session.mood)
            Text(session.name).font(.headline).lineLimit(lines == 1 ? 1 : 2)
          }
          Text(session.ask?.title ?? session.excerpt).font(.body).lineLimit(lines).frame(maxWidth: .infinity, alignment: .leading)
        }
        .contentShape(.rect)
      }
      .buttonStyle(.plain)
      .accessibilityElement(children: .combine)
      .accessibilityValue(session.mood?.words ?? "au repos")
      MicButton(session: session)
    }
    .padding(.bottom, 6)
  }
}

private struct SessionRow: View {
  var session: WristSession

  var body: some View {
    NavigationLink(value: session.id) {
      HStack(spacing: 8) {
        Mark(mood: session.mood)
        VStack(alignment: .leading, spacing: 1) {
          Text(session.name).font(.body.weight(.medium)).lineLimit(2)
          Text(session.mood?.words ?? "au repos").font(.footnote).foregroundStyle(session.mood?.tint ?? Ink.soft)
        }
        Spacer(minLength: 0)
      }
      .multilineTextAlignment(.leading)
      .foregroundStyle(.primary)
    }
    .card()
    .accessibilityElement(children: .combine)
  }
}

extension View {
  /// Une ligne sur toute la largeur, au texte calé à gauche : la capsule du système centre et coupe.
  func card() -> some View { buttonBorderShape(.roundedRectangle(radius: 16)).buttonSizing(.flexible) }
}

struct Mark: View {
  var mood: LiveMood?

  var body: some View {
    if let mood { DropMark(mood: mood, size: 20) } else { DropShape().fill(Ink.sunken).frame(width: 20, height: 20).accessibilityHidden(true) }
  }
}

struct Warning: View {
  var text: String
  var symbol: String

  var body: some View {
    Label(text, systemImage: symbol).font(.footnote.weight(.semibold)).foregroundStyle(Ink.warn)
  }
}

/// Un message qui n'est pas arrivé reste à l'écran.
private struct PendingRow: View {
  @Environment(WristModel.self) private var model
  var item: WristModel.Outgoing

  var body: some View {
    Button { model.sheet = item.parcel } label: {
      VStack(alignment: .leading, spacing: 2) {
        Text(title).font(.footnote.weight(.semibold)).foregroundStyle(Ink.warn)
        Text(item.parcel.label).font(.body).lineLimit(1).foregroundStyle(.primary)
      }
      .multilineTextAlignment(.leading)
      .frame(maxWidth: .infinity, alignment: .leading)
    }
    .card()
    .accessibilityElement(children: .combine)
  }

  private var title: String {
    switch item.stage {
    case .sending: "Envoi"
    case .waiting: "Attend l’iPhone"
    case .done(.uncertain): "Envoi incertain"
    case .done: "Non envoyé"
    }
  }
}

/// La dictée du système, en un geste.
struct MicButton: View {
  @Environment(WristModel.self) private var model
  var session: WristSession

  var body: some View {
    TextFieldLink(prompt: Text("Votre message")) {
      Label(session.ask?.question == nil ? "Parler" : "Répondre", systemImage: "mic.fill")
        .font(.title3.weight(.semibold))
        .frame(maxWidth: .infinity, minHeight: 36)
    } onSubmit: { text in
      model.compose(text, for: session)
    }
    .buttonStyle(.borderedProminent)
    .buttonSizing(.flexible)
    .tint(Ink.action)
    .accessibilityLabel(session.ask?.question == nil ? "Parler à \(session.name)" : "Répondre à \(session.name)")
  }
}
