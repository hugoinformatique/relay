import MerjaKit
import SwiftUI

struct RootView: View {
  @Environment(AppModel.self) private var model
  @Environment(\.scenePhase) private var phase
  @Namespace private var space

  var body: some View {
    @Bindable var model = model
    Group {
      if model.isLocked { LockView() } else if let store = model.store { Tabs().environment(store).id(store.server.id) } else { WelcomeView() }
    }
    .sheet(item: $model.sheet) { sheet in
      Group {
        switch sheet {
        case .newSession(let folder, let draft): NewSessionView(folder: folder, message: draft.bare)
        case .settings: SettingsView()
        case .pairing(let link): PairingView(link: link, isFound: false)
        case .found(let link): PairingView(link: link, isFound: true)
        case .scanner: ScannerView()
        case .carry(let session): CarrySheet(session: session)
        case .setup: if let flow = model.setup { SetupView(flow: flow) }
        }
      }
      .environment(model)
      .tint(Ink.accent)
      // Sans branche selon qu'un serveur est là : la feuille garde son écran quand il arrive.
      .environment(model.store)
    }
    .overlay(alignment: .top) { TroubleBanner() }
    .overlay(alignment: .top) { ConfirmationBanner() }
    .task(id: phase == .active && model.isSeeking) { if phase == .active, model.isSeeking { await model.doorbell.listen() } }
    .onChange(of: model.doorbell.offers) { model.offered() }
    .task(id: phase) { if phase == .active { await model.update.look() } }
    .modifier(UpdateAlert(update: model.update, isFree: model.sheet == nil && !model.isLocked && model.news.due.isEmpty))
    .modifier(NewsSheet())
  }
}

/// Une version plus récente attend dans TestFlight.
private struct UpdateAlert: ViewModifier {
  @Bindable var update: UpdateWatch
  /// Une fenêtre déjà ouverte passe d'abord.
  var isFree: Bool

  func body(content: Content) -> some View {
    content.alert(
      tr("Merja \(update.available?.version ?? "") est disponible"),
      isPresented: Binding { update.isAnnounced && isFree } set: { if !$0, isFree { update.isAnnounced = false } }
    ) {
      Button(tr("Mettre à jour")) { Task { await update.open() } }
      Button(tr("Plus tard"), role: .cancel) { update.postpone() }
    } message: {
      let summary = update.available?.summary.map { "\($0)\n\n" } ?? ""
      Text(tr("\(summary)Vous avez la \(UpdateWatch.installed). La mise à jour se fait dans TestFlight."))
    }
  }
}

private struct Tabs: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store

  var body: some View {
    @Bindable var model = model
    TabView(selection: $model.tab) {
      Tab(tr("Agents"), image: "merja.drops", value: AppTab.agents) { AgentsView() }
        .badge(Self.badge(store.asks.count))
      Tab(tr("Projets"), systemImage: "folder", value: AppTab.projects) { ProjectsView() }
      Tab(tr("Relectures"), systemImage: "arrow.triangle.pull", value: AppTab.pulls) { PullsView() }
        .badge(Self.badge(store.pulls.map { PullGroups($0).asked.count } ?? 0))
      Tab(tr("Consommation"), systemImage: "gauge.with.dots.needle.50percent", value: AppTab.usage) { UsageView() }
    }
    // Repliée en descendant, la barre le restait au retour d'une conversation : iOS garde cet état tant qu'on ne
    // remonte pas la liste, même après l'avoir cachée. La tenir ouverte sous un écran empilé la remet à neuf.
    .tabBarMinimizeBehavior(model.paths[model.tab]?.isEmpty == false ? .never : .onScrollDown)
    .tabViewBottomAccessory(isEnabled: model.tab != .agents && !store.asks.isEmpty) { AskAccessory() }
  }

  /// Un nombre confié à iOS s'écrirait « ٣ » en arabe, quand toute l'app écrit « 3 ».
  private static func badge(_ count: Int) -> Text? { count > 0 ? Text(verbatim: "\(count)") : nil }
}

/// La demande en attente suit l'utilisateur d'un onglet à l'autre, posée sur la barre.
private struct AskAccessory: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @Environment(\.tabViewBottomAccessoryPlacement) private var placement

  var body: some View {
    if let ask = store.asks.first {
      Button { model.show(session: ask.session.id) } label: {
        HStack(spacing: 10) {
          DropMark(mood: .asking, size: 22)
          VStack(alignment: .leading, spacing: 0) {
            Text(ask.session.name).font(.subheadline.weight(.semibold)).lineLimit(1)
            if placement != .inline { Text(ask.request.content.brief.title).font(.caption).foregroundStyle(Ink.soft).lineLimit(1) }
          }
          Spacer(minLength: 8)
          if store.asks.count > 1 { Text(verbatim: "\(store.asks.count)").font(.subheadline.weight(.semibold)).monospacedDigit().foregroundStyle(Ink.warn) }
          Image(systemName: "chevron.forward").font(.caption.weight(.semibold)).foregroundStyle(Ink.soft)
        }
        .padding(.horizontal, 16)
        .contentShape(.rect)
      }
      .buttonStyle(.plain)
      .accessibilityHint(tr("Ouvre la demande"))
    }
  }
}

/// Ce qui vient d'échouer, en haut de l'écran, le temps de le lire.
struct TroubleBanner: View {
  @Environment(AppModel.self) private var model

  var body: some View {
    ZStack {
      if let trouble = model.trouble {
        VStack(alignment: .leading, spacing: 2) {
          Text(trouble.what).font(.subheadline.weight(.semibold))
          Text(trouble.fix).font(.footnote).foregroundStyle(Ink.soft)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(16)
        .glassEffect(.regular.interactive(), in: .rect(cornerRadius: 24))
        .padding(.horizontal, 12)
        .transition(.move(edge: .top).combined(with: .opacity))
        .onTapGesture { model.trouble = nil }
        .gesture(DragGesture(minimumDistance: 8).onEnded { if $0.translation.height < 0 { model.trouble = nil } })
        .accessibilityAddTraits(.isButton)
        .accessibilityHint(tr("Touchez pour fermer"))
        .task(id: trouble) {
          AccessibilityNotification.Announcement("\(trouble.what). \(trouble.fix)").post()
          try? await Task.sleep(for: .seconds(6))
          if !Task.isCancelled { model.trouble = nil }
        }
      }
    }
    .animation(.snappy, value: model.trouble)
  }
}

/// Le mode choisi depuis l'icône de l'app, redit en haut de l'écran.
private struct ConfirmationBanner: View {
  @Environment(AppModel.self) private var model

  var body: some View {
    ZStack {
      if let text = model.confirmation {
        Text(text).font(.subheadline.weight(.semibold))
          .padding(.horizontal, 18).padding(.vertical, 12)
          .glassEffect(.regular, in: .capsule)
          .transition(.move(edge: .top).combined(with: .opacity))
          .task(id: text) {
            AccessibilityNotification.Announcement(text).post()
            try? await Task.sleep(for: .seconds(2.5))
            if !Task.isCancelled { model.confirmation = nil }
          }
      }
    }
    .animation(.snappy, value: model.confirmation)
  }
}

private struct LockView: View {
  @Environment(AppModel.self) private var model

  var body: some View {
    VStack(spacing: 24) {
      DropMark(mood: .working, size: 72)
      Button(tr("Déverrouiller Merja")) { Task { await unlock() } }.prominent().controlSize(.large)
    }
    .frame(maxWidth: .infinity, maxHeight: .infinity)
    .background(Ink.page)
    .task { await unlock() }
  }

  private func unlock() async { if await Guard.confirm(tr("Ouvrir Merja")) { model.isLocked = false } }
}
