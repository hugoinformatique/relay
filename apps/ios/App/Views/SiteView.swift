import RelayKit
import SwiftUI
import WebKit

/// L'app qu'un agent est en train de coder, telle qu'elle tourne sur le serveur.
struct SiteView: View {
  @Environment(AppModel.self) private var model
  @Environment(\.dismiss) private var dismiss
  @Environment(\.scenePhase) private var phase
  @Bindable var visit: SiteVisit
  @State private var isShowing = false

  private var browser: Browser { visit.browser }

  var body: some View {
    NavigationStack {
      ZStack {
        Surface(view: browser.view).ignoresSafeArea()
        if let trouble = visit.trouble {
          FailureView(failure: trouble, retry: { await visit.retry() }).padding().frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top).background(Ink.page)
        }
      }
      .overlay(alignment: .top) { if browser.isLoading { LoadingLine(value: browser.progress) } }
      .background(Ink.page)
      .navigationTitle(visit.site.place).navigationSubtitle("\(visit.site.program), port \(String(visit.site.port))")
      .toolbarTitleDisplayMode(.inline)
      .toolbar { toolbar }
    }
    .onAppear { visit.start() }
    .onDisappear { visit.stop() }
    .onChange(of: phase == .background) { _, isAsleep in if isAsleep { visit.stop() } else { visit.start() } }
  }

  @ToolbarContentBuilder private var toolbar: some ToolbarContent {
    ToolbarItem(placement: .cancellationAction) { Button("Fermer", systemImage: "xmark") { dismiss() } }
    if visit.pages.count > 1 {
      ToolbarItem(placement: .topBarTrailing) {
        Menu("Autres apps du projet", systemImage: "square.on.square") {
          Picker("App", selection: $visit.site) { ForEach(visit.pages, id: \.port) { Text("\($0.place), \(String($0.port))").tag($0) } }
        }
      }
    }
    ToolbarItemGroup(placement: .bottomBar) {
      Button("Page précédente", systemImage: "chevron.backward") { browser.view.goBack() }.disabled(!browser.canGoBack)
      Button("Page suivante", systemImage: "chevron.forward") { browser.view.goForward() }.disabled(!browser.canGoForward)
      if browser.isLoading { Button("Arrêter le chargement", systemImage: "xmark") { browser.view.stopLoading() } } else { Button("Recharger", systemImage: "arrow.clockwise") { browser.reload() } }
    }
    ToolbarSpacer(.flexible, placement: .bottomBar)
    ToolbarItem(placement: .bottomBar) { showButton }
  }

  @ViewBuilder private var showButton: some View {
    let sessions = visit.listeners
    Group {
      if sessions.count > 1 {
        Menu("Montrer à l’agent", systemImage: "camera.viewfinder") { ForEach(sessions) { one in Button(one.name) { show(to: one) } } }
      } else if let only = sessions.first {
        Button("Montrer à l’agent", systemImage: "camera.viewfinder") { show(to: only) }
      }
    }
    .disabled(isShowing || visit.trouble != nil)
  }

  private func show(to session: Session) {
    Task {
      isShowing = true
      let shown = await model.attempt { try await visit.show(to: session) }
      isShowing = false
      dismiss()
      guard shown != nil else { return }
      Haptics.drop()
      if visit.session == nil { model.show(session: session.id) }
    }
  }
}

private struct Surface: UIViewRepresentable {
  var view: WKWebView
  func makeUIView(context: Context) -> WKWebView { view }
  func updateUIView(_ view: WKWebView, context: Context) {}
}

/// L'avancement du chargement, posé sous la barre.
private struct LoadingLine: View {
  var value: Double
  var body: some View {
    GeometryReader { box in Capsule().fill(Ink.accent).frame(width: box.size.width * max(0.06, value)) }
      .frame(height: 3)
      .animation(.easeOut(duration: 0.2), value: value)
      .accessibilityHidden(true)
  }
}

struct SiteRow: View {
  var site: Site

  var body: some View {
    HStack(spacing: 12) {
      Image(systemName: site.page ? "macwindow" : "curlybraces").foregroundStyle(Ink.soft).frame(width: 24)
      VStack(alignment: .leading, spacing: 1) {
        Text(site.place).font(.body).lineLimit(1).truncationMode(.middle)
        Text(site.page ? site.program : "\(site.program), sans page d’accueil").font(.caption).foregroundStyle(Ink.soft).lineLimit(1)
      }
      Spacer(minLength: 8)
      Text(String(site.port)).font(.subheadline).monospacedDigit().foregroundStyle(Ink.soft)
      Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(Ink.soft)
    }
    .contentShape(.rect)
    .accessibilityElement(children: .combine)
  }
}

extension Site {
  /// Une copie de travail se reconnaît à sa branche, à défaut à son dossier.
  var place: String { branch ?? Format.name(of: folder) }
}
