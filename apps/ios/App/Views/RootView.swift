import RelayKit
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
        case .newSession(let folder, let draft): NewSessionView(folder: folder, message: draft)
        case .settings: SettingsView()
        case .pairing(let link): PairingView(link: link, isFound: false)
        case .found(let link): PairingView(link: link, isFound: true)
        case .scanner: ScannerView()
        }
      }
      .environment(model)
      .tint(Ink.accent)
      .modifier(WithStore(store: model.store))
    }
    .overlay(alignment: .top) { TroubleBanner() }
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
      "Relay \(update.available?.version ?? "") est disponible",
      isPresented: Binding { update.isAnnounced && isFree } set: { if !$0, isFree { update.isAnnounced = false } }
    ) {
      Button("Mettre à jour") { Task { await update.open() } }
      Button("Plus tard", role: .cancel) { update.postpone() }
    } message: {
      let summary = update.available?.summary.map { "\($0)\n\n" } ?? ""
      Text("\(summary)Vous avez la \(UpdateWatch.installed). La mise à jour se fait dans TestFlight.")
    }
  }
}

private struct WithStore: ViewModifier {
  var store: ServerStore?
  func body(content: Content) -> some View { if let store { content.environment(store) } else { content } }
}

private struct Tabs: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store

  var body: some View {
    @Bindable var model = model
    TabView(selection: $model.tab) {
      Tab("Agents", systemImage: "drop", value: AppTab.agents) { AgentsView() }
        .badge(store.asks.count)
      Tab("Projets", systemImage: "folder", value: AppTab.projects) { ProjectsView() }
      Tab("Relectures", systemImage: "arrow.triangle.pull", value: AppTab.pulls) { PullsView() }
        .badge(store.pulls.map { PullGroups($0).asked.count } ?? 0)
      Tab("Consommation", systemImage: "gauge.with.dots.needle.50percent", value: AppTab.usage) { UsageView() }
    }
    // Repliée en descendant, la barre le restait au retour d'une conversation : iOS garde cet état tant qu'on ne
    // remonte pas la liste, même après l'avoir cachée. La tenir ouverte sous un écran empilé la remet à neuf.
    .tabBarMinimizeBehavior(model.paths[model.tab]?.isEmpty == false ? .never : .onScrollDown)
    .tabViewBottomAccessory(isEnabled: model.tab != .agents && !store.asks.isEmpty) { AskAccessory() }
  }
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
          if store.asks.count > 1 { Text("\(store.asks.count)").font(.subheadline.weight(.semibold)).monospacedDigit().foregroundStyle(Ink.warn) }
          Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(Ink.soft)
        }
        .padding(.horizontal, 16)
        .contentShape(.rect)
      }
      .buttonStyle(.plain)
      .accessibilityHint("Ouvre la demande")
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
        .accessibilityHint("Touchez pour fermer")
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

private struct LockView: View {
  @Environment(AppModel.self) private var model

  var body: some View {
    VStack(spacing: 24) {
      DropMark(mood: .working, size: 72)
      Button("Déverrouiller Relay") { Task { await unlock() } }.prominent().controlSize(.large)
    }
    .frame(maxWidth: .infinity, maxHeight: .infinity)
    .background(Ink.page)
    .task { await unlock() }
  }

  private func unlock() async { if await Guard.confirm("Ouvrir Relay") { model.isLocked = false } }
}
