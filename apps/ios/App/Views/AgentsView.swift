import RelayKit
import SwiftUI

/// L'accueil : ce qui attend une réponse, puis qui travaille, puis le reste.
struct AgentsView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @State private var renaming: Session?
  @State private var closing: Session?
  @State private var name = ""
  @State private var typed = ""
  @State private var answer: SearchAnswer?

  var body: some View {
    @Bindable var model = model
    NavigationStack(path: Binding { model.paths[.agents] ?? [] } set: { model.paths[.agents] = $0 }) {
      List {
        if !typed.trimmingCharacters(in: .whitespaces).isEmpty { SearchResultsList(typed: typed, answer: answer) } else {
        Section {
          Header().bare(EdgeInsets(top: 4, leading: 16, bottom: 10, trailing: 16))
          if !store.asks.isEmpty { AskDeck(asks: store.asks).bare(EdgeInsets(top: 0, leading: 16, bottom: 0, trailing: 16)) }
        }
        // D'un bord à l'autre : la carte que l'on glisse sort de l'écran, pas d'un cadre invisible.
        .listSectionMargins(.horizontal, 0)
        if store.can("digest") || store.can("routines") {
          Section {
            if store.can("digest") { NavigationLink(value: Route.today) { Label("Aujourd’hui", systemImage: "calendar") }.rowCard() }
            if store.can("routines") { NavigationLink(value: Route.routines) { Label("Tâches programmées", systemImage: "clock.arrow.circlepath") }.rowCard() }
          }
        }
        Loaded(value: store.sessions, failure: store.failures[.sessions] ?? offline, retry: { store.resume() }) { sessions in
          if sessions.isEmpty {
            Quiet(title: "Aucune session", message: "Touchez + pour confier une première tâche à Claude Code ou à Codex, ou pour ouvrir un terminal.").bare()
          }
          section("Au travail", sessions.filter { mood($0) == .working })
          // La première est déjà en haut, avec sa demande.
          let shown = store.asks.first?.session.id
          section(shown == nil ? "Vous attendent" : "Vous attendent aussi", sessions.filter { mood($0) == .asking && $0.id != shown })
          section("Au repos", sessions.filter { [.done, .limited, .unknown].contains(mood($0)) && $0.state != .interrupted })
          section("Interrompues", sessions.filter { $0.state == .interrupted })
        }
        }
      }
      .listStyle(.insetGrouped)
      .listSectionSpacing(18)
      .page()
      .searchable(text: $typed, placement: .navigationBarDrawer(displayMode: .automatic), prompt: "Sessions et conversations")
      .modifier(ConversationSearch(typed: typed, answer: $answer))
      .refreshable { await refresh() }
      .navigationTitle("Agents")
      .toolbarTitleDisplayMode(.inline)
      .toolbar {
        ToolbarItem(placement: .topBarLeading) { Button("Réglages", systemImage: "gearshape") { model.sheet = .settings } }
        ToolbarItem(placement: .principal) { ServerTitle() }
        ToolbarItem(placement: .topBarTrailing) {
          Button("Nouvelle session", systemImage: "plus") { model.sheet = .newSession(folder: nil, draft: "") }.prominent()
        }
      }
      .navigationDestination(for: Route.self) { Destination(route: $0) }
    }
    .alert("Renommer la session", isPresented: Binding { renaming != nil } set: { if !$0 { renaming = nil } }, presenting: renaming) { session in
      TextField("Nom", text: $name)
      Button("Annuler", role: .cancel) {}
      Button("Renommer") { Task { await model.attempt { _ = try await store.api.rename(session.id, to: name); await store.read(.sessions) } } }
    }
    .confirmationDialog("Terminer « \(closing?.name ?? "") » ?", isPresented: Binding { closing != nil } set: { if !$0 { closing = nil } }, titleVisibility: .visible, presenting: closing) { session in
      ClosingChoices(session: session) { copy in Task { await model.attempt { try await store.close(session, withCopy: copy) } } }
    } message: { ClosingChoices.message($0) }
  }

  private var offline: Failure? { if case .offline(let failure) = store.link { failure } else { nil } }

  private func refresh() async {
    store.resume()
    async let sessions: Void = store.read(.sessions)
    async let live: Void = store.read(.live)
    _ = await (sessions, live)
  }

  private func mood(_ session: Session) -> LiveMood { session.mood }

  @ViewBuilder private func section(_ title: String, _ sessions: [Session]) -> some View {
    if !sessions.isEmpty {
      Section {
        ForEach(sessions) { session in
          NavigationLink(value: Route.session(session.id)) { SessionRow(session: session, line: store.line(session.id)) }
            .rowCard()
            .swipeActions(edge: .trailing) {
              Button("Terminer", systemImage: "xmark") { closing = session }.tint(Ink.danger)
              Button("Renommer", systemImage: "pencil") { rename(session) }.tint(Ink.action)
            }
            .swipeActions(edge: .leading) {
              if session.mood == .working { Button("Arrêter", systemImage: "stop.fill") { stop(session) }.tint(Ink.action) }
              if session.state == .interrupted { Button("Rouvrir", systemImage: "arrow.clockwise") { reopen(session) }.tint(Ink.ok) }
            }
            .contextMenu {
              if session.state == .interrupted { Button("Rouvrir", systemImage: "arrow.clockwise") { reopen(session) } }
              if session.mood == .working { Button("Arrêter", systemImage: "stop.fill") { stop(session) } }
              Button("Renommer", systemImage: "pencil") { rename(session) }
              Button("Nouvelle session ici", systemImage: "plus") { model.sheet = .newSession(folder: session.cwd, draft: "") }
              Button("Terminer", systemImage: "xmark", role: .destructive) { closing = session }
            } preview: { SessionPreview(session: session).environment(store) }
        }
      } header: { SectionTitle(title, count: sessions.count) }
    }
  }

  private func rename(_ session: Session) { (name, renaming) = (session.name, session) }
  private func stop(_ session: Session) {
    Haptics.warning()
    Task { await model.attempt { try await store.api.interrupt(session.id) } }
  }
  private func reopen(_ session: Session) {
    Task { await model.attempt { _ = try await store.api.reopen(session.id); await store.read(.sessions) } }
  }
}

extension Session {
  var mood: LiveMood {
    if state == .interrupted { return .unknown }
    if waiting { return .asking }
    if working == true || agents.contains(where: { $0.state == .running }) { return .working }
    // Entre deux demandes à la suite, rien n'est fini.
    if queued > 0, queueHold == nil { return .working }
    if limited { return .limited }
    return kind.talks ? .done : .unknown
  }

  func toolLabel(_ assistants: [Assistant]?) -> String {
    if let assistant { return assistants?.first { $0.id == assistant }?.name ?? assistant.capitalized }
    return kind.toolName
  }
}

/// Une phrase dit l'essentiel, sans avoir à lire la liste.
private struct Header: View {
  @Environment(ServerStore.self) private var store

  var body: some View {
    VStack(alignment: .leading, spacing: 6) {
      switch store.link {
      case .offline(let failure):
        Text(failure.what).font(.largeTitle.weight(.bold))
        Text(failure.fix).font(.subheadline).foregroundStyle(Ink.soft)
        if !failure.isFinal { Button("Réessayer maintenant") { store.resume() }.buttonStyle(.bordered).padding(.top, 6) }
      default:
        Text(store.live?.headline ?? "Connexion au serveur").font(.largeTitle.weight(.bold))
          .contentTransition(.numericText()).fixedSize(horizontal: false, vertical: true)
      }
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .accessibilityElement(children: .contain)
    .accessibilityAddTraits(.isHeader)
  }
}

private struct ServerTitle: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store

  var body: some View {
    Menu {
      ForEach(model.servers) { server in
        Button { model.open(server) } label: { if server == store.server { Label(server.name, systemImage: "checkmark") } else { Text(server.name) } }
      }
      Button("Relier un autre serveur", systemImage: "qrcode.viewfinder") { model.sheet = .scanner }
    } label: {
      HStack(spacing: 6) {
        Circle().fill(store.link == .online ? Ink.ok : store.link == .connecting ? Color.secondary : Ink.danger).frame(width: 7, height: 7)
        Text(store.server.name).font(.headline).foregroundStyle(.primary).lineLimit(1)
        Image(systemName: "chevron.down").font(.caption2.weight(.bold)).foregroundStyle(Ink.soft)
      }
    }
    .accessibilityLabel("Serveur \(store.server.name), \(store.link == .online ? "relié" : "hors ligne")")
  }
}

struct SessionRow: View {
  @Environment(ServerStore.self) private var store
  @Environment(\.dynamicTypeSize) private var typeSize
  var session: Session
  var line: LiveLine?

  var body: some View {
    HStack(alignment: .top, spacing: 12) {
      SessionMark(mood: session.mood, size: 28).padding(.top, 1)
      VStack(alignment: .leading, spacing: 3) {
        HStack(alignment: .firstTextBaseline) {
          Text(session.name).font(.body.weight(.semibold)).lineLimit(lines)
          if !isLarge {
            Spacer(minLength: 8)
            time(.trailing)
          }
        }
        Text(whereabouts).font(.subheadline).foregroundStyle(Ink.soft).lineLimit(lines)
        if isLarge { time(.leading) }
        if let doing { Text(doing).font(.subheadline).foregroundStyle(session.mood == .limited ? Ink.danger : .primary).lineLimit(lines).truncationMode(.tail).contentTransition(.opacity) }
        if let tasks = line?.tasks, session.mood == .working { TaskBar(done: tasks.done, total: tasks.total).padding(.top, 4) }
      }
    }
    .padding(.vertical, 4)
    .accessibilityElement(children: .combine)
    .accessibilityValue(session.mood.words)
  }

  /// Le projet, puis ce qui distingue cette session des autres : son équipe, sa copie ou son outil.
  private var whereabouts: String {
    if let lead = session.lead.flatMap(store.session) { return "\(session.place), équipe de \(lead.name)" }
    let copy = session.projectPath == nil ? "" : ", copie"
    return "\(session.place)\(copy), \(session.toolLabel(store.assistants))"
  }

  /// En très grands caractères, l'heure passe à la ligne et laisse sa place au nom.
  private var isLarge: Bool { typeSize.isAccessibilitySize }
  private var lines: Int { isLarge ? 2 : 1 }

  private func time(_ side: HorizontalAlignment) -> some View {
    Group {
      if session.mood == .working, let since = line?.sinceMs {
        Text(Format.date(ms: since), style: .timer).multilineTextAlignment(side == .leading ? .leading : .trailing)
          .frame(maxWidth: isLarge ? .infinity : 70, alignment: side == .leading ? .leading : .trailing)
      } else { Text(Format.ago(ms: session.lastActivityMs ?? session.createdAtMs)) }
    }
    .font(.subheadline).foregroundStyle(Ink.soft).monospacedDigit()
  }

  private var doing: String? {
    switch session.mood {
    case .working:
      let agents = session.agents.count { $0.state == .running }
      if session.working != true, agents > 0 { return "\(Format.plural(agents, "sous-agent", "sous-agents")) au travail" }
      return line?.step?.sentence ?? session.title
    case .limited: return "Limite du compte atteinte"
    default: return nil
    }
  }
}

/// Terminer une session, et sa copie de travail si elle en a une.
struct ClosingChoices: View {
  @Environment(ServerStore.self) private var store
  var session: Session
  var close: (_ withCopy: Bool) -> Void

  var body: some View {
    Button("Terminer la session", role: .destructive) { close(false) }
    if session.projectPath != nil, store.can("projects.copies") { Button("Terminer et retirer sa copie", role: .destructive) { close(true) } }
  }

  static func message(_ session: Session) -> Text {
    let copy = session.projectPath == nil ? "" : " Sa copie de travail n’est pas retirée si elle contient du travail non enregistré."
    return Text("Ce qui tourne dedans s’arrête. La conversation reste sur le serveur.\(copy)")
  }
}

struct TaskBar: View {
  var done: Int
  var total: Int

  var body: some View {
    HStack(spacing: 8) {
      GeometryReader { box in
        Capsule().fill(Ink.sunken).overlay(alignment: .leading) { Capsule().fill(Ink.water).frame(width: max(5, box.size.width * CGFloat(done) / CGFloat(max(total, 1)))) }
      }
      .frame(height: 5)
      Text("\(done) sur \(total)").font(.caption).foregroundStyle(Ink.soft).monospacedDigit().contentTransition(.numericText())
    }
    .animation(.snappy, value: done)
    .accessibilityElement(children: .ignore)
    .accessibilityLabel("\(done) tâches faites sur \(total)")
  }
}

/// Les derniers mots de la conversation, sous un appui long.
private struct SessionPreview: View {
  @Environment(ServerStore.self) private var store
  var session: Session

  var body: some View {
    let conversation = store.conversation(session.id)
    VStack(alignment: .leading, spacing: 12) {
      Text(session.name).font(.headline)
      if let text = lastWords(conversation) { MarkdownView(text: text, size: .small) } else {
        Text(session.kind.talks ? "Aucun message pour l’instant" : "Terminal").font(.subheadline).foregroundStyle(Ink.soft)
      }
    }
    .padding(20)
    .frame(width: 330, alignment: .leading)
    .frame(maxHeight: 420, alignment: .top)
    .background(Ink.card)
    .task { if session.kind.talks { await conversation.read() } }
  }

  private func lastWords(_ conversation: Conversation) -> String? {
    conversation.chat?.items.reversed().lazy.compactMap { item in if case .assistant(let said) = item.content { said.text } else { nil } }.first
  }
}

struct Destination: View {
  var route: Route
  var body: some View {
    switch route {
    case .session(let id): SessionView(id: id)
    case .subagent(let session, let id, let name): SubagentView(session: session, id: id, name: name)
    case .project(let id): ProjectView(id: id)
    case .pull(let project, let number): PullView(project: project, number: number)
    case .review(let project, let folder, let session): ReviewView(project: project, folder: folder, session: session)
    case .today: TodayView()
    case .routines: RoutinesView()
    case .routine(let id): RoutineView(id: id)
    case .issue(let project, let number): IssueView(project: project, number: number)
    }
  }
}
