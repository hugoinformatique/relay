import RelayKit
import SwiftUI

/// Demandes à la suite, juste au-dessus du champ. L'agent les envoie une à une, iPhone éteint ou non.
struct WaitingList: View {
  @Environment(AppModel.self) private var model
  var conversation: Conversation
  var session: Session
  /// Faux quand la session ne peut rien recevoir : la suite se lit et se vide, sans plus.
  var isOpen = true

  private var queue: Queue? { conversation.queue }
  private var isPaused: Bool { queue?.hold == .paused || queue?.hold == .failed }

  var body: some View {
    if let queue, !queue.items.isEmpty {
      VStack(alignment: .leading, spacing: 0) {
        HStack(spacing: 8) {
          Text(status(queue)).font(.footnote).foregroundStyle(queue.hold == .limit || queue.hold == .failed ? Ink.danger : Ink.soft)
            .frame(maxWidth: .infinity, alignment: .leading)
          if queue.hold != .closed {
            Button(isPaused ? "Reprendre" : "Mettre en pause") { run { try await conversation.pause(!isPaused) } }
              .font(.footnote.weight(.semibold)).frame(minHeight: 44)
          }
        }
        .padding(.horizontal, 18)
        // Au-delà de trois, la liste défile : la conversation reste visible.
        if queue.items.count > 3 { ScrollView { rows(queue.items) }.frame(height: 154) } else { rows(queue.items) }
      }
      .padding(.vertical, 6)
      .glassEffect(.regular, in: .rect(cornerRadius: 24))
      .transition(.move(edge: .bottom).combined(with: .opacity))
      .accessibilityElement(children: .contain).accessibilityLabel("À la suite")
    } else if session.limited, isOpen, let queue, queue.items.isEmpty {
      Comeback(conversation: conversation, session: session)
    }
  }

  private func status(_ queue: Queue) -> String {
    switch queue.hold {
    case .limit: queue.resumesAtMs.map { "Limite atteinte, reprise \(Format.when(ms: $0))" } ?? "Limite atteinte, reprise au retour du compte"
    case .paused: "Suite en pause"
    case .closed: "La suite attend la réouverture"
    case .question: "La suite attend votre réponse"
    case .failed: "Dernier envoi incertain : vérifiez la conversation, puis reprenez"
    case nil, .unknown: "Part quand \(session.kind.toolName) a fini"
    }
  }

  private func rows(_ items: [QueuedMessage]) -> some View {
    VStack(spacing: 0) {
      ForEach(Array(items.enumerated()), id: \.element.id) { index, item in
        HStack(spacing: 10) {
          Text("\(index + 1)").font(.footnote.monospacedDigit()).foregroundStyle(Ink.soft)
          Text(label(item)).font(.subheadline).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
          if !item.images.isEmpty, !item.text.isEmpty {
            Label("\(item.images.count)", systemImage: "photo").font(.footnote).foregroundStyle(Ink.soft)
              .accessibilityLabel(Format.plural(item.images.count, "image", "images"))
          }
          Menu { choices(item) } label: {
            Image(systemName: "ellipsis").foregroundStyle(Ink.soft).frame(width: 44, height: 44).contentShape(.rect)
          }
          .buttonStyle(.plain).accessibilityLabel("Actions sur la demande \(index + 1)")
        }
        .padding(.leading, 18).padding(.trailing, 6)
        .contentShape(.rect).contextMenu { choices(item) }
        .transition(.opacity)
      }
    }
  }

  private func label(_ item: QueuedMessage) -> String {
    if item.resume { return "Reprendre le travail arrêté" }
    return item.text.isEmpty ? Format.plural(item.images.count, "image", "images") : item.text
  }

  @ViewBuilder private func choices(_ item: QueuedMessage) -> some View {
    if isOpen {
      if !item.resume { Button("Modifier", systemImage: "pencil") { run { try await conversation.edit(item) } } }
      Button("Envoyer maintenant", systemImage: "arrow.up") { run { try await conversation.sendNow(item) } }
    }
    Button("Retirer de la suite", systemImage: "trash", role: .destructive) { run { try await conversation.unqueue(item) } }
  }

  private func run(_ action: @escaping () async throws -> Void) {
    Haptics.tick()
    Task { await model.attempt(action) }
  }
}

/// À la limite du compte : reprendre tout seul quand il revient.
private struct Comeback: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  var conversation: Conversation
  var session: Session

  private var until: Int? {
    guard let account = store.account(of: session) else { return nil }
    let windows = Advisor.reading(store.usage?.accounts.first { $0.accountId == account.id }, nowMs: Format.ms(.now))
    return Advisor.limit(windows, refused: true) ?? nil
  }

  var body: some View {
    HStack(spacing: 8) {
      Text("Limite du compte atteinte").font(.footnote).foregroundStyle(Ink.danger).frame(maxWidth: .infinity, alignment: .leading)
      Button(until.map { "Reprendre \(Format.when(ms: $0))" } ?? "Reprendre à son retour") {
        Haptics.tick()
        Task { await model.attempt { try await conversation.enqueue("Continue", resume: true) } }
      }
      .font(.footnote.weight(.semibold)).frame(minHeight: 44)
    }
    .padding(.horizontal, 18)
    .glassEffect(.regular, in: .rect(cornerRadius: 24))
    .transition(.move(edge: .bottom).combined(with: .opacity))
  }
}
