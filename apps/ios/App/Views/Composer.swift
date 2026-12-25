import RelayKit
import SwiftUI

/// Écrire à l'agent. Tant qu'il travaille et que le champ est vide, le bouton l'arrête.
struct Composer: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @Bindable var conversation: Conversation
  var session: Session
  @FocusState private var isWriting: Bool
  @Namespace private var glass

  private var text: String { conversation.draft.trimmingCharacters(in: .whitespacesAndNewlines) }
  private var pictures: [Picture] { conversation.pictures }
  private var isEmpty: Bool { text.isEmpty && pictures.isEmpty }
  private var isBusy: Bool { conversation.chat?.busy == true }
  private var isBlocked: Bool { conversation.chat?.requests.isEmpty == false }

  var body: some View {
    VStack(spacing: 8) {
      if !matches.isEmpty { suggestions }
      GlassEffectContainer(spacing: 8) {
        HStack(alignment: .bottom, spacing: 8) {
          PictureMenu(conversation: conversation).disabled(isBlocked)
            .glassEffect(.regular.interactive(), in: .circle)
            .glassEffectID("join", in: glass)
          VStack(alignment: .leading, spacing: 0) {
            if !pictures.isEmpty { PictureRow(pictures: pictures) { conversation.detach($0) } }
            TextField("Message", text: $conversation.draft, prompt: .hint(isBlocked ? "Répondez d’abord à la demande" : "Écrire à \(session.kind.toolName)"), axis: .vertical)
              .lineLimit(1...7).focused($isWriting).disabled(isBlocked)
              .padding(.horizontal, 18).padding(.vertical, 13)
              .frame(minHeight: 50)
              .accessibilityLabel("Message à \(session.kind.toolName)")
          }
          .glassEffect(.regular.interactive(), in: .rect(cornerRadius: 25))
          .glassEffectID("field", in: glass)
          if isBusy, isEmpty {
            action("Arrêter", "stop.fill", nil) { stop() }
          } else if !isEmpty {
            action("Envoyer", "arrow.up", Ink.accent) { send() }.disabled(isBlocked || pictures.contains { $0.saved == nil })
          }
        }
      }
    }
    .padding(.horizontal, 12).padding(.vertical, 8)
    .animation(.snappy(duration: 0.25), value: isEmpty)
    .animation(.snappy(duration: 0.25), value: pictures.map(\.id))
    .animation(.snappy(duration: 0.25), value: isBusy)
    .task(id: conversation.draft.hasPrefix("/")) { if conversation.draft.hasPrefix("/") { await conversation.loadCommands() } }
  }

  private func action(_ label: String, _ symbol: String, _ tint: Color?, _ run: @escaping () -> Void) -> some View {
    Button(action: run) { Image(systemName: symbol).font(.body.weight(.bold)).foregroundStyle(tint == nil ? Color.primary : Ink.card).frame(width: 50, height: 50) }
      .glassEffect(.regular.tint(tint).interactive(), in: .circle)
      .glassEffectID("action", in: glass)
      .glassEffectTransition(.matchedGeometry)
      .buttonStyle(.plain)
      .accessibilityLabel(label)
  }

  private var matches: [ChatCommand] {
    guard conversation.draft.hasPrefix("/"), !conversation.draft.contains(" "), let commands = conversation.commands else { return [] }
    let typed = conversation.draft.dropFirst().lowercased()
    return Array(commands.filter { typed.isEmpty || $0.name.lowercased().contains(typed) }.prefix(6))
  }

  private var suggestions: some View {
    VStack(alignment: .leading, spacing: 0) {
      ForEach(matches, id: \.name) { command in
        Button {
          Haptics.tick()
          conversation.draft = "/\(command.name) "
        } label: {
          VStack(alignment: .leading, spacing: 0) {
            Text("/\(command.name)").font(.subheadline.weight(.semibold))
            if let description = command.description { Text(command.terminal ? "\(description), dans le terminal" : description).font(.caption).foregroundStyle(Ink.soft).lineLimit(1) }
          }
          .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading).padding(.horizontal, 16).contentShape(.rect)
        }
        .buttonStyle(.plain)
      }
    }
    .padding(.vertical, 6)
    .glassEffect(.regular, in: .rect(cornerRadius: 24))
    .transition(.move(edge: .bottom).combined(with: .opacity))
  }

  private func send() {
    let message = text
    conversation.draft = ""
    Haptics.drop()
    Task { if await model.attempt({ try await conversation.send(message) }) == nil, conversation.draft.isEmpty { conversation.draft = message } }
  }

  private func stop() {
    Haptics.warning()
    Task { await model.attempt { try await conversation.interrupt() } }
  }
}
