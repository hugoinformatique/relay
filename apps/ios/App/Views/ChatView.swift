import RelayKit
import SwiftUI

struct ChatView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  var session: Session
  var openTerminal: () -> Void
  var talk: () -> Void
  var rewind: (String) -> Void

  var body: some View {
    let conversation = store.conversation(session.id)
    ChatThread(conversation: conversation, session: session, tail: AnyView(tail(conversation)), rewind: rewind)
      .safeAreaBar(edge: .bottom, spacing: 0) {
        if conversation.chat?.state == .ready || conversation.chat == nil { Composer(conversation: conversation, session: session, talk: talk) } else {
          WaitingList(conversation: conversation, session: session, isOpen: false).padding(.horizontal, 12).padding(.vertical, 8)
        }
      }
      .task(id: Waiting(count: session.queued, hold: session.queueHold)) { await conversation.readQueue() }
      // Une demande de plus : l'agent vient de garder un état.
      .task(id: Kept(asked: conversation.chat?.lastUserOrder, can: store.can("sessions.points"))) {
        if store.can("sessions.points") { await conversation.readPoints() }
      }
      .task(id: session.id) {
        await conversation.watch()
        // Le nettoyage attend la fin de la tâche : l'écran est parti.
        while !Task.isCancelled { try? await Task.sleep(for: .seconds(3600)) }
        conversation.leave()
      }
  }

  private struct Kept: Hashable {
    var asked: Int?
    var can: Bool
  }

  /// Ce que la liste des sessions dit de la suite : un changement la fait relire.
  private struct Waiting: Hashable {
    var count: Int
    var hold: QueueHold?
  }

  @ViewBuilder private func tail(_ conversation: Conversation) -> some View {
    if let chat = conversation.chat {
      ForEach(chat.requests.prefix(1)) { request in
        AskCard(ask: Ask(session: session, request: request), showsSession: false).id(request.id)
          .transition(.scale(scale: 0.95, anchor: .bottom).combined(with: .opacity))
      }
      if chat.requests.count > 1 { Text("Puis \(Format.plural(chat.requests.count - 1, "autre demande", "autres demandes"))").font(.footnote).foregroundStyle(Ink.soft) }
      if let notice = notice(chat) {
        VStack(alignment: .leading, spacing: 10) {
          Text(notice.0).font(.headline)
          Text(notice.1).font(.subheadline).foregroundStyle(Ink.soft)
          Button("Ouvrir le terminal", action: openTerminal).buttonStyle(.bordered)
        }
        .padding(18).frame(maxWidth: .infinity, alignment: .leading).card()
      }
    }
  }

  private func notice(_ chat: Chat) -> (String, String)? {
    let tool = session.kind.toolName
    return switch chat.state {
    case .starting: ("\(tool) n’est pas encore prêt", "Il attend peut-être une réponse dans le terminal : dossier à approuver ou connexion au compte.")
    case .readOnly: ("Questions et autorisations dans le terminal", "Cette session a été ouverte avant l’arrivée du chat. Les prochaines y répondront ici.")
    case .toolTooOld: ("Cette version de \(tool) ne permet pas le chat", "Mettez l’outil à jour dans les réglages, ou continuez dans le terminal.")
    case .closed: ("\(tool) est fermé", "La conversation reste lisible. Relancez l’outil depuis le terminal pour la continuer.")
    case .ready, .interrupted, .unknown: nil
    }
  }
}

/// Le fil. Il suit la fin tant que l'on n'est pas remonté lire.
struct ChatThread: View {
  @Environment(AppModel.self) private var model
  var conversation: Conversation
  var session: Session
  var tail: AnyView
  var rewind: ((String) -> Void)?
  @State private var position = ScrollPosition(edge: .bottom)
  /// Ce que l'écran montre.
  @State private var isAtEnd = true
  /// Ce que la personne veut : seul son doigt arrête le suivi de la fin.
  @State private var follows = true
  @State private var isLoading = false

  /// Ce qui déplace la fin : un message, le clavier, la barre de saisie.
  private nonisolated struct Extent: Equatable {
    var content: CGFloat
    var room: CGFloat
    var inset: CGFloat
  }

  private nonisolated static func isAtEnd(_ view: ScrollGeometry) -> Bool {
    view.visibleRect.maxY >= view.contentSize.height - 60
  }

  var body: some View {
    ScrollView {
      LazyVStack(alignment: .leading, spacing: 18) {
        if let chat = conversation.chat {
          if chat.hasEarlier {
            Button { earlier() } label: { if isLoading { ProgressView() } else { Text("Afficher la suite plus ancienne") } }
              .font(.subheadline).buttonStyle(.bordered).frame(maxWidth: .infinity)
          }
          if chat.items.isEmpty, conversation.outgoing.isEmpty, chat.requests.isEmpty, chat.state == .ready { Welcome(tool: session.kind.toolName) }
          let anchors = rewind == nil ? [:] : Rewind.anchors(conversation.points, chat.items)
          ForEach(conversation.passages) { passage in
            PassageView(passage: passage, session: session, agents: chat.agents, rewind: back(passage, anchors))
          }
          ForEach(conversation.outgoing) { message in
            UserBubble(text: message.text, images: message.images, isWaiting: true)
          }
          let running = chat.agents.filter { $0.state == .running }
          if !running.isEmpty { Subagents(agents: running, session: session.id) }
          if chat.busy, chat.requests.isEmpty { Working(tool: session.kind.toolName) }
          tail
        } else if let failure = conversation.failure { FailureView(failure: failure) { await conversation.read() } } else {
          ProgressView().controlSize(.large).frame(maxWidth: .infinity).padding(.vertical, 80)
        }
      }
      .padding(.horizontal, 18).padding(.vertical, 14)
      .animation(.snappy, value: conversation.chat?.requests)
    }
    .defaultScrollAnchor(.bottom, for: .initialOffset)
    // La suite plus ancienne arrive par le haut : garder sous les yeux ce qu’on lisait.
    .defaultScrollAnchor(isLoading ? .bottom : .top, for: .sizeChanges)
    // Le texte qui défile ne se mélange pas au titre.
    .scrollEdgeEffectStyle(.hard, for: .top)
    .scrollPosition($position)
    .scrollDismissesKeyboard(.interactively)
    .onScrollGeometryChange(for: Bool.self, of: Self.isAtEnd) { _, end in withAnimation(.snappy) { isAtEnd = end } }
    .onScrollGeometryChange(for: Extent.self) { Extent(content: $0.contentSize.height, room: $0.containerSize.height, inset: $0.contentInsets.bottom) } action: { _, _ in
      if follows { position.scrollTo(edge: .bottom) }
    }
    .onScrollPhaseChange { _, phase, context in
      if phase == .interacting { follows = false } else if phase == .idle { follows = Self.isAtEnd(context.geometry) }
    }
    .onChange(of: conversation.outgoing.count) { before, now in
      // Envoyer ramène à la fin, même depuis plus haut.
      if now > before { follow() }
    }
    .overlay(alignment: .bottomTrailing) {
      if !isAtEnd, !follows {
        Button("Revenir en bas", systemImage: "arrow.down") { follow() }
          .labelStyle(.iconOnly).buttonStyle(.glass).buttonBorderShape(.circle).controlSize(.large)
          .padding(16).transition(.scale(scale: 0.8).combined(with: .opacity))
      }
    }
  }

  private func back(_ passage: Passage, _ anchors: [String: String]) -> (() -> Void)? {
    guard case .item(let item) = passage, let point = anchors[item.id] else { return nil }
    return { rewind?(point) }
  }

  private func follow() {
    follows = true
    withAnimation(.smooth) { position.scrollTo(edge: .bottom) }
  }

  private func earlier() {
    Task {
      isLoading = true
      await model.attempt { try await conversation.earlier() }
      try? await Task.sleep(for: .milliseconds(120))
      isLoading = false
    }
  }
}

private struct Welcome: View {
  var tool: String
  var body: some View {
    VStack(alignment: .leading, spacing: 6) {
      Text("\(tool) vous écoute").font(.title2.weight(.semibold))
      Text("Décrivez ce que vous voulez faire. Tapez / pour ses commandes.").foregroundStyle(Ink.soft)
    }
    .padding(.top, 40)
  }
}

private struct Working: View {
  var tool: String
  var body: some View {
    HStack(spacing: 8) {
      LivingDrop(size: 24)
      Text("\(tool) travaille").font(.subheadline).foregroundStyle(Ink.soft)
    }
    .accessibilityElement(children: .combine)
  }
}

struct PassageView: View {
  var passage: Passage
  var session: Session
  var agents: [ChatAgent]
  /// Présent sur une demande dont l'état d'avant est gardé.
  var rewind: (() -> Void)?

  var body: some View {
    switch passage {
    case .work(let steps): WorkView(steps: steps, session: session.id, agents: agents)
    case .item(let item):
      switch item.content {
      case .user(let said):
        UserBubble(text: said.text, images: said.images, isWaiting: false)
          .contextMenu {
            Button("Copier", systemImage: "doc.on.doc") { UIPasteboard.general.string = said.text }
            if let rewind { Button("Revenir avant cette demande", systemImage: "arrow.uturn.backward") { rewind() } }
          }
      case .assistant(let said):
        MarkdownView(text: said.text).frame(maxWidth: .infinity, alignment: .leading)
          .contextMenu {
            Button("Copier", systemImage: "doc.on.doc") { UIPasteboard.general.string = said.text }
            ShareLink(item: said.text) { Label("Partager", systemImage: "square.and.arrow.up") }
          }
      case .notice(let notice): NoticeRow(notice: notice)
      case .tool, .reasoning, .unknown: EmptyView()
      }
    }
  }
}

private struct UserBubble: View {
  var text: String
  var images: Int
  var isWaiting: Bool

  var body: some View {
    VStack(alignment: .trailing, spacing: 4) {
      if !text.isEmpty {
        Text(text).textSelection(.enabled).padding(.horizontal, 15).padding(.vertical, 10)
          .background(Ink.accent.opacity(0.15), in: .rect(cornerRadii: .init(topLeading: 20, bottomLeading: 20, bottomTrailing: 6, topTrailing: 20)))
          .opacity(isWaiting ? 0.65 : 1)
      }
      if images > 0 { Text(Format.plural(images, "image jointe", "images jointes")).font(.caption).foregroundStyle(Ink.soft) }
      if isWaiting { Text("Envoyé, sera lu à la prochaine étape").font(.caption).foregroundStyle(Ink.soft) }
    }
    .frame(maxWidth: .infinity, alignment: .trailing)
    .padding(.leading, 44)
    .accessibilityElement(children: .combine)
    .accessibilityLabel(images > 0 ? "Vous : \(text), \(Format.plural(images, "image jointe", "images jointes"))" : "Vous : \(text)")
  }
}

private struct NoticeRow: View {
  var notice: ChatContent.Notice

  var body: some View {
    let title = switch notice.kind {
    case .command: "Commande"
    case .output: "Réponse de la commande"
    case .compacted: "Conversation résumée pour libérer du contexte"
    case .interrupted: "Arrêté à votre demande"
    case .error: "L’outil a signalé une erreur"
    case .unknown: ""
    }
    VStack(alignment: .leading, spacing: 4) {
      Text(title).font(.footnote).foregroundStyle(notice.kind == .error ? Ink.danger : Ink.soft)
      if let text = notice.text, !text.isEmpty { Text(text).font(.footnote.monospaced()).textSelection(.enabled) }
    }
    .frame(maxWidth: .infinity, alignment: .leading)
  }
}

private struct Subagents: View {
  @Environment(AppModel.self) private var model
  var agents: [ChatAgent]
  var session: String

  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      ForEach(agents) { agent in
        NavigationLink(value: Route.subagent(session: session, id: agent.id, name: agent.title ?? "Sous-agent")) {
          HStack(spacing: 10) {
            LivingDrop(size: 22)
            VStack(alignment: .leading, spacing: 0) {
              Text(agent.title ?? "Sous-agent").font(.subheadline.weight(.medium)).lineLimit(1)
              if let activity = agent.activity { Text(activity).font(.caption).foregroundStyle(Ink.soft).lineLimit(1) }
            }
            Spacer(minLength: 8)
            if let since = agent.startedAtMs { Text(Format.date(ms: since), style: .timer).font(.caption).monospacedDigit().foregroundStyle(Ink.soft) }
            Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(.tertiary)
          }
          .padding(12).contentShape(.rect)
        }
        .buttonStyle(.plain)
      }
    }
    .card()
  }
}

/// Ce que fait un sous-agent, en lecture.
struct SubagentView: View {
  @Environment(ServerStore.self) private var store
  var session: String
  var id: String
  var name: String
  @State private var chat: Chat?
  @State private var failure: Failure?

  var body: some View {
    ScrollView {
      LazyVStack(alignment: .leading, spacing: 18) {
        if let chat {
          if chat.items.isEmpty { Text("Ce sous-agent n’a encore rien écrit").foregroundStyle(Ink.soft) }
          if let owner = store.session(session) { ForEach(Passage.group(chat.items)) { PassageView(passage: $0, session: owner, agents: []) } }
        } else if let failure { FailureView(failure: failure) { await read() } } else { ProgressView().controlSize(.large).frame(maxWidth: .infinity).padding(.vertical, 80) }
      }
      .padding(18)
    }
    .background(Ink.page)
    .navigationTitle(name).toolbarTitleDisplayMode(.inline)
    .toolbarVisibility(.hidden, for: .tabBar)
    .task {
      while !Task.isCancelled {
        await read()
        try? await Task.sleep(for: .seconds(4))
      }
    }
  }

  private func read() async {
    do { (chat, failure) = (try await store.api.chat(session, agent: id), nil) } catch { failure = error as? Failure }
  }
}
