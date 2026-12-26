import RelayKit
import SwiftUI

/// Une session : la conversation, et le terminal de l'autre côté.
struct SessionView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @Environment(\.dismiss) private var dismiss
  var id: String
  @State private var showsTerminal = false
  @State private var isRenaming = false
  @State private var isClosing = false
  @State private var isMoving = false
  @State private var name = ""
  @State private var visit: SiteVisit?
  @State private var hands: HandsFree?
  @State private var rewinding: Rewinding?

  /// Le retour en arrière, ouvert sur la liste ou sur une demande.
  private struct Rewinding: Identifiable {
    var point: String?
    var id: String { point ?? "" }
  }

  var body: some View {
    Group {
      if let session = store.session(id) {
        ZStack {
          if session.state == .interrupted { Interrupted(session: session) } else if session.kind.talks && !showsTerminal {
            ChatView(session: session, openTerminal: { flip() }, talk: { talk(session) }, rewind: { rewinding = Rewinding(point: $0) }).transition(.move(edge: .leading).combined(with: .opacity))
          } else {
            TerminalScreen(session: session).transition(.move(edge: .trailing).combined(with: .opacity))
          }
        }
        .toolbar { toolbar(session) }
        .fullScreenCover(item: $hands) { HandsFreeView(hands: $0).environment(store).environment(model).tint(Ink.accent) }
        .navigationTitle(session.name)
        .navigationSubtitle(subtitle(session))
        .alert("Renommer la session", isPresented: $isRenaming) {
          TextField("Nom", text: $name)
          Button("Annuler", role: .cancel) {}
          Button("Renommer") { Task { await model.attempt { _ = try await store.api.rename(id, to: name); await store.read(.sessions) } } }
        }
        .confirmationDialog("Terminer cette session ?", isPresented: $isClosing, titleVisibility: .visible) {
          ClosingChoices(session: session) { copy in
            Task { if await model.attempt({ try await store.close(session, withCopy: copy) }) != nil { dismiss() } }
          }
        } message: { ClosingChoices.message(session) }
        .sheet(item: $rewinding) { PointsSheet(session: session, first: $0.point).environment(store).environment(model).tint(Ink.accent) }
        .sheet(isPresented: $isMoving) { AccountSheet(session: session).environment(store).environment(model) }
      } else {
        FailureView(failure: Failure("session_not_found")).padding().frame(maxHeight: .infinity, alignment: .top)
      }
    }
    .background(Ink.page)
    .toolbarTitleDisplayMode(.inline)
    .toolbarVisibility(.hidden, for: .tabBar)
    .task { await store.followSites() }
    .fullScreenCover(item: $visit) { SiteView(visit: $0) }
  }

  private func subtitle(_ session: Session) -> String {
    let line = store.line(id)
    return switch session.mood {
    case .working: line?.step?.sentence ?? "Au travail"
    case .asking: "Vous attend"
    case .limited: "Limite du compte atteinte"
    default: "\(session.place), \(session.toolLabel(store.assistants))"
    }
  }

  private func flip() { withAnimation(.snappy) { showsTerminal.toggle() } }

  private func talk(_ session: Session) { hands = HandsFree(session, store: store) }

  @ToolbarContentBuilder private func toolbar(_ session: Session) -> some ToolbarContent {
    if let site = store.sites(of: session).first, site.page {
      ToolbarItem(placement: .topBarTrailing) {
        Button("Voir l’app", systemImage: "macwindow") { visit = SiteVisit(site, session: session.kind.talks ? session : nil, store: store) }
      }
    }
    if session.kind.talks, session.state != .interrupted {
      ToolbarItem(placement: .topBarTrailing) {
        Button(showsTerminal ? "Conversation" : "Terminal", systemImage: showsTerminal ? "bubble.left.and.text.bubble.right" : "terminal") { flip() }
          .contentTransition(.symbolEffect(.replace))
      }
    }
    ToolbarItem(placement: .topBarTrailing) {
      Menu {
        // Pendant que l'agent travaille, le bouton du champ sert à l'arrêter : les mains libres restent ici.
        if session.kind.talks, session.state != .interrupted { Button("Mains libres", systemImage: "waveform") { talk(session) } }
        if session.kind.talks { Button("Changer de compte", systemImage: "person.crop.circle") { isMoving = true } }
        if store.can("projects.commit"), let project = store.project(of: session), project.git != nil {
          Button("Relire et enregistrer", systemImage: "checklist") {
            model.paths[model.tab, default: []].append(.review(project: project.id, folder: session.projectPath == nil ? nil : session.cwd, session: session.kind.talks ? id : nil))
          }
        }
        if session.kind == .claude || session.kind == .codex, store.can("sessions.points") {
          Button("Retour en arrière", systemImage: "arrow.uturn.backward") { rewinding = Rewinding() }
        }
        Button("Renommer", systemImage: "pencil") { (name, isRenaming) = (session.name, true) }
        Button("Nouvelle session ici", systemImage: "plus") { model.sheet = .newSession(folder: session.cwd, draft: "") }
        if let conversation = session.conversationId { Button("Copier l’identifiant", systemImage: "doc.on.doc") { UIPasteboard.general.string = conversation } }
        Divider()
        Button("Terminer la session", systemImage: "xmark", role: .destructive) { isClosing = true }.tint(.red)
      } label: { Label("Plus", systemImage: "ellipsis") }
    }
  }
}

private struct Interrupted: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  var session: Session
  @State private var isOpening = false

  var body: some View {
    VStack(spacing: 0) {
      if session.kind.talks { ChatThread(conversation: store.conversation(session.id), session: session, tail: AnyView(EmptyView())) } else { Spacer() }
      VStack(alignment: .leading, spacing: 12) {
        Text("Session interrompue").font(.headline)
        Text("Le serveur a redémarré, ou l’outil s’est arrêté. Rouvrez-la pour reprendre où elle en était.").font(.subheadline).foregroundStyle(Ink.soft)
        Button {
          Task {
            isOpening = true
            await model.attempt { _ = try await store.api.reopen(session.id); await store.read(.sessions) }
            isOpening = false
          }
        } label: { if isOpening { ProgressView().frame(maxWidth: .infinity) } else { Text("Rouvrir").frame(maxWidth: .infinity) } }
          .prominent().controlSize(.large).disabled(isOpening)
      }
      .padding(18).card(28).padding(16)
    }
    .task {
      let conversation = store.conversation(session.id)
      if session.kind.talks { await conversation.watch() }
    }
  }
}

/// Poursuivre avec un autre compte, le mieux placé d'abord.
struct AccountSheet: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @Environment(\.dismiss) private var dismiss
  var session: Session
  @State private var moving: String?

  var body: some View {
    let tool: ToolId = session.kind == .codex ? .codex : .claude
    let current = store.account(of: session)
    let ranked = Advisor.rank(store.candidates(tool).filter { $0.account.id != current?.id }, nowMs: Format.ms(.now))
    NavigationStack {
      List {
        if let current {
          Section { AccountRow(account: current, windows: windows(current), note: "Compte de cette session").rowCard() }
        }
        Section {
          if ranked.isEmpty { Text("Aucun autre compte \(tool.name) n’est connecté sur ce serveur. Ajoutez-en un depuis l’app Mac.").foregroundStyle(Ink.soft).rowCard() }
          ForEach(ranked, id: \.accountId) { advice in
            if let account = store.accounts?.accounts.first(where: { $0.id == advice.accountId }) {
              Button { move(to: account) } label: {
                HStack {
                  AccountRow(account: account, windows: windows(account), note: advice.words)
                  if moving == account.id { ProgressView() }
                }
              }
              .buttonStyle(.plain).disabled(moving != nil).rowCard()
            }
          }
        } header: { SectionTitle("Continuer avec") } footer: { Note("La conversation est recopiée dans l’autre compte. L’original reste en place.") }
      }
      .page()
      .navigationTitle("Changer de compte").toolbarTitleDisplayMode(.inline)
      .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Fermer", systemImage: "xmark") { dismiss() } } }
    }
    .presentationDetents([.medium, .large])
    .task { await store.read(.accounts); await store.read(.usage) }
  }

  private func windows(_ account: Account) -> [Quota.Window] {
    Advisor.reading(store.usage?.accounts.first { $0.accountId == account.id }, nowMs: Format.ms(.now)).map { .init(minutes: $0.minutes, used: $0.used, resetsAtMs: $0.resetsAtMs) }
  }

  private func move(to account: Account) {
    Task {
      moving = account.id
      let moved = await model.attempt { try await store.api.move(session.id, to: account.id) }
      await store.read(.sessions)
      moving = nil
      if moved != nil {
        Haptics.drop()
        dismiss()
      }
    }
  }
}

struct AccountRow: View {
  var account: Account
  var windows: [Quota.Window]
  var note: String

  var body: some View {
    VStack(alignment: .leading, spacing: 5) {
      Text(account.default ? "Principal" : account.label).font(.body.weight(.semibold))
      Text(note).font(.subheadline).foregroundStyle(Ink.soft)
      if !windows.isEmpty {
        HStack(spacing: 14) {
          ForEach(windows, id: \.minutes) { window in
            HStack(spacing: 6) {
              Text(window.short).foregroundStyle(Ink.soft)
              Capsule().fill(Ink.sunken).overlay(alignment: .leading) { GeometryReader { box in Capsule().fill(window.rest < 10 ? Ink.danger : Ink.water).frame(width: box.size.width * window.rest / 100) } }
                .frame(width: 54, height: 6)
              Text(Format.percent(window.rest)).monospacedDigit()
            }
            .font(.caption)
          }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(windows.map { "reste \(Format.percent($0.rest)) sur \($0.name)" }.joined(separator: ", "))
      }
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .contentShape(.rect)
  }
}

extension Advisor.Advice {
  /// Pourquoi ce compte, en une phrase.
  var words: String {
    let span = { (minutes: Int) in minutes == Advisor.fiveHours ? "sur 5 heures" : "sur 7 jours" }
    return switch reason {
    case .blocked(let until): until.map { "À sa limite, de retour \(Format.when(ms: $0))" } ?? "À sa limite"
    case .expiring(let minutes, let at, let rest): "\(Format.percent(rest)) \(span(minutes)) seraient perdus \(Format.when(ms: at))"
    case .unknown: only ? "Les autres comptes sont à leur limite" : "Limites encore inconnues"
    case .room(let rest): only ? "Les autres comptes sont à leur limite" : "Le plus de marge, reste \(Format.percent(rest))"
    case .least(let rest): only ? "Les autres comptes sont à leur limite" : "Presque plein, reste \(Format.percent(rest))"
    }
  }
}
