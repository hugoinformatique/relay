import MerjaKit
import SwiftUI

struct ChatView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @Environment(\.scenePhase) private var phase
  var session: Session
  var openTerminal: () -> Void
  var talk: () -> Void
  var rewind: (String) -> Void

  var body: some View {
    let conversation = store.conversation(session.id)
    ChatThread(conversation: conversation, session: session, tail: AnyView(tail(conversation)), rewind: rewind)
      .safeAreaBar(edge: .bottom, spacing: 0) {
        if conversation.chat?.state == .ready || conversation.chat == nil { Composer(conversation: conversation, session: session, talk: talk) } else {
          VStack(spacing: 8) { WaitingList(conversation: conversation, session: session, isOpen: false) }.padding(.horizontal, 12).padding(.vertical, 8)
        }
      }
      .task(id: Waiting(count: session.queued, hold: session.queueHold)) { await conversation.readQueue() }
      .task(id: Awaited(count: session.waits, can: store.can("sessions.waits"))) {
        await conversation.readWaits(capable: store.can("sessions.waits"), count: session.waits)
      }
      .task(id: Flagged(session: session.id, isOn: session.recap, can: store.can("sessions.recap"))) {
        await conversation.readRecap(capable: store.can("sessions.recap"), flagged: session.recap)
        while conversation.recap?.state == .writing, !Task.isCancelled {
          try? await Task.sleep(for: .seconds(3))
          await conversation.readRecap(capable: true, flagged: true)
        }
      }
      .task(id: Flagged(session: session.id, isOn: session.topic, can: store.can("sessions.topic"))) {
        await conversation.readTopic(capable: store.can("sessions.topic"), flagged: session.topic)
      }
      // Fin d'un tour, conversation changée au repos, retour dans l'app.
      .task(id: Proven(revision: conversation.chat?.revision, busy: conversation.chat?.busy, can: store.can("sessions.proofs"), isActive: phase == .active)) {
        if phase == .active { await conversation.readProofs(capable: store.can("sessions.proofs")) }
      }
      // Un tour fini : la conversation a peut-être beaucoup grossi.
      .task(id: conversation.chat?.busy) { await store.read(.usage) }
      // Une demande de plus : l'agent vient de garder un état.
      .task(id: Kept(asked: conversation.chat?.lastUserOrder, can: keepsPoints)) {
        if keepsPoints { await conversation.readPoints() }
      }
      .task(id: session.id) {
        await conversation.watch()
        // Le nettoyage attend la fin de la tâche : l'écran est parti.
        while !Task.isCancelled { try? await Task.sleep(for: .seconds(3600)) }
        conversation.leave()
      }
  }

  /// Ni un agent reconnu dans un terminal ni un autre outil n'ont de points de retour.
  private var keepsPoints: Bool { store.can("sessions.points") && (session.kind == .claude || session.kind == .codex) }

  private struct Proven: Hashable {
    var revision: Int?
    var busy: Bool?
    var can: Bool
    var isActive: Bool
  }

  private struct Awaited: Hashable {
    var count: Int
    var can: Bool
  }

  /// La reprise ou la carte d'une session, à relire quand l'une change.
  private struct Flagged: Hashable {
    var session: String
    var isOn: Bool
    var can: Bool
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
      if chat.requests.count > 1 { Text(tr("Puis \(Format.plural(chat.requests.count - 1, "autre demande", "autres demandes"))")).font(.footnote).foregroundStyle(Ink.soft) }
      // À la place d'une question : une demande d'autorisation passe devant.
      if session.topic, chat.requests.isEmpty, let topic = conversation.topic {
        TopicCard(conversation: conversation, topic: topic).id(topic.createdAtMs)
          .transition(.scale(scale: 0.95, anchor: .bottom).combined(with: .opacity))
      }
      if let notice = notice(chat) {
        VStack(alignment: .leading, spacing: 10) {
          Text(notice.0).font(.headline)
          Text(notice.1).font(.subheadline).foregroundStyle(Ink.soft)
          Button(tr("Ouvrir le terminal"), action: openTerminal).buttonStyle(.bordered)
        }
        .padding(18).frame(maxWidth: .infinity, alignment: .leading).card()
      }
    }
  }

  private func notice(_ chat: Chat) -> (String, String)? {
    let tool = session.toolName
    return switch chat.state {
    case .starting: (tr("\(tool) n’est pas encore prêt"), tr("Il attend peut-être une réponse dans le terminal : dossier à approuver ou connexion au compte."))
    case .readOnly: (tr("Questions et autorisations dans le terminal"), tr("Cette session a été ouverte avant l’arrivée du chat. Les prochaines y répondront ici."))
    case .toolTooOld: (tr("Cette version de \(tool) ne permet pas le chat"), tr("Mettez l’outil à jour dans les réglages, ou continuez dans le terminal."))
    case .closed: (tr("\(tool) est fermé"), tr("La conversation reste lisible. Relancez l’outil depuis le terminal pour la continuer."))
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
          CarryLinks(session: session)
          if chat.hasEarlier {
            Button { earlier() } label: { if isLoading { ProgressView() } else { Text(tr("Afficher la suite plus ancienne")) } }
              .font(.subheadline).buttonStyle(.bordered).frame(maxWidth: .infinity)
          }
          if chat.items.isEmpty, conversation.outgoing.isEmpty, chat.requests.isEmpty, chat.state == .ready { Welcome(tool: session.toolName) }
          let anchors = rewind == nil ? [:] : Rewind.anchors(conversation.points, chat.items)
          ForEach(conversation.passages) { passage in
            PassageView(passage: passage, session: session, agents: chat.agents, rewind: back(passage, anchors))
          }
          ForEach(conversation.outgoing) { message in
            UserBubble(text: message.text, images: message.images, files: message.files.map { .init(name: $0) }, isWaiting: true)
          }
          let running = chat.agents.filter { $0.state == .running }
          if !running.isEmpty { Subagents(agents: running, session: session.id) }
          if chat.busy, chat.requests.isEmpty { Working(tool: session.toolName) }
          if !conversation.proofs.isEmpty, !chat.busy, chat.requests.isEmpty, conversation.outgoing.isEmpty { ProofLine(conversation: conversation) }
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
        Button(tr("Revenir en bas"), systemImage: "arrow.down") { follow() }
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
      Text(tr("\(tool) vous écoute")).font(.title2.weight(.semibold))
      Text(tr("Décrivez ce que vous voulez faire. Tapez / pour ses commandes.")).foregroundStyle(Ink.soft)
    }
    .padding(.top, 40)
  }
}

private struct Working: View {
  var tool: String
  var body: some View {
    HStack(spacing: 8) {
      LivingDrop(size: 24)
      Text(tr("\(tool) travaille")).font(.subheadline).foregroundStyle(Ink.soft)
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
        let sent = Attached.sent(said.text)
        UserBubble(text: sent.text, images: said.images, files: sent.files, isWaiting: false)
          .contextMenu {
            Button(tr("Copier"), systemImage: "doc.on.doc") { UIPasteboard.general.string = said.text }
            ShareLink(item: said.text) { Label(tr("Partager"), systemImage: "square.and.arrow.up") }
            if let rewind { Button(tr("Revenir avant cette demande"), systemImage: "arrow.uturn.backward") { rewind() } }
          }
      case .assistant(let said):
        MarkdownView(text: said.text).frame(maxWidth: .infinity, alignment: .leading)
          .contextMenu {
            Button(tr("Copier"), systemImage: "doc.on.doc") { UIPasteboard.general.string = said.text }
            ShareLink(item: said.text) { Label(tr("Partager"), systemImage: "square.and.arrow.up") }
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
  var files: [Attached.Sent]
  var isWaiting: Bool

  private var spoken: String {
    let joined = (images > 0 ? [Format.plural(images, "image jointe", "images jointes")] : []) + files.map { $0.extracted ? tr("fichier \($0.name), texte extrait") : tr("fichier \($0.name)") }
    return Format.joined([tr("Vous : \(text)")] + joined)
  }

  var body: some View {
    VStack(alignment: .trailing, spacing: 4) {
      if !text.isEmpty {
        // Le menu de sélection d'iOS répond au même appui long que celui de Merja et le remplaçait parfois : plus de
        // « Revenir avant cette demande ». Il ne reste que sur un message en attente, qui n'a pas de menu.
        Group { if isWaiting { Text(text).textSelection(.enabled) } else { Text(text) } }.reading(text, fills: false).padding(.horizontal, 15).padding(.vertical, 10)
          .background(Ink.accent.opacity(0.15), in: .rect(cornerRadii: .init(topLeading: 20, bottomLeading: 20, bottomTrailing: 6, topTrailing: 20)))
          .opacity(isWaiting ? 0.65 : 1)
      }
      if images > 0 { Text(Format.plural(images, "image jointe", "images jointes")).font(.caption).foregroundStyle(Ink.soft) }
      ForEach(Array(files.enumerated()), id: \.offset) { _, file in
        Label(file.name, systemImage: "doc").font(.caption).foregroundStyle(Ink.soft).lineLimit(1).truncationMode(.middle)
        if file.extracted { Text(tr("Texte extrait")).font(.caption2).foregroundStyle(Ink.soft) }
      }
      if isWaiting { Text(tr("Envoyé, sera lu à la prochaine étape")).font(.caption).foregroundStyle(Ink.soft) }
    }
    .frame(maxWidth: .infinity, alignment: .trailing)
    .padding(.leading, 44)
    .accessibilityElement(children: .combine)
    .accessibilityLabel(spoken)
  }
}

private struct NoticeRow: View {
  var notice: ChatContent.Notice

  var body: some View {
    let title = switch notice.kind {
    case .command: tr("Commande")
    case .output: tr("Réponse de la commande")
    case .compacted: tr("Conversation résumée pour libérer du contexte")
    case .interrupted: tr("Arrêté à votre demande")
    case .error: tr("L’outil a signalé une erreur")
    case .unknown: ""
    }
    VStack(alignment: .leading, spacing: 4) {
      Text(title).font(.footnote).foregroundStyle(notice.kind == .error ? Ink.danger : Ink.soft)
      if let text = notice.text, !text.isEmpty { Text(text).font(.footnote.monospaced()).latin().textSelection(.enabled) }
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
        NavigationLink(value: Route.subagent(session: session, id: agent.id, name: agent.title ?? tr("Sous-agent"))) {
          HStack(spacing: 10) {
            LivingDrop(size: 22)
            VStack(alignment: .leading, spacing: 0) {
              Text(agent.title ?? tr("Sous-agent")).font(.subheadline.weight(.medium)).lineLimit(1)
              if let activity = agent.activity { Text(activity).font(.caption).foregroundStyle(Ink.soft).lineLimit(1) }
            }
            Spacer(minLength: 8)
            if let since = agent.startedAtMs { Text(Format.date(ms: since), style: .timer).environment(\.locale, Tongue.current.locale).font(.caption).monospacedDigit().foregroundStyle(Ink.soft) }
            Image(systemName: "chevron.forward").font(.caption.weight(.semibold)).foregroundStyle(.tertiary)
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
          if chat.items.isEmpty { Text(tr("Ce sous-agent n’a encore rien écrit")).foregroundStyle(Ink.soft) }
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
