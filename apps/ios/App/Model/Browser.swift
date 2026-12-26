import CryptoKit
import RelayKit
import UIKit
import WebKit

/// La page d'une app en développement, et ce qu'il faut pour la parcourir.
@Observable final class Browser: NSObject {
  @ObservationIgnored let view: WKWebView
  private(set) var progress = 1.0
  private(set) var isLoading = false
  private(set) var canGoBack = false
  private(set) var canGoForward = false
  private(set) var failure: Failure?
  @ObservationIgnored private var watches: [NSKeyValueObservation] = []
  @ObservationIgnored private var home: URL?

  init(server: String, project: String) {
    let settings = WKWebViewConfiguration()
    settings.websiteDataStore = WKWebsiteDataStore(forIdentifier: SiteMemory.id(server, project))
    settings.allowsInlineMediaPlayback = true
    // Des sites reconnaissent Safari à ces mots, absents d'une page affichée dans une app.
    settings.applicationNameForUserAgent = "Version/26.0 Mobile/15E148 Safari/604.1"
    view = WKWebView(frame: .zero, configuration: settings)
    super.init()
    view.navigationDelegate = self
    view.uiDelegate = self
    view.allowsBackForwardNavigationGestures = true
    view.isOpaque = false
    view.backgroundColor = .clear
    watches = [
      watch(\.estimatedProgress) { $0.progress = $1 }, watch(\.isLoading) { $0.isLoading = $1 },
      watch(\.canGoBack) { $0.canGoBack = $1 }, watch(\.canGoForward) { $0.canGoForward = $1 },
    ]
  }

  private func watch<Value: Sendable>(_ path: KeyPath<WKWebView, Value>, _ adopt: @escaping @MainActor (Browser, Value) -> Void) -> NSKeyValueObservation {
    view.observe(path, options: [.new]) { [weak self] _, change in
      guard let value = change.newValue else { return }
      // WebKit n'annonce ces changements que sur le fil principal.
      MainActor.assumeIsolated { if let self { adopt(self, value) } }
    }
  }

  func open(port: Int) {
    guard let url = URL(string: "http://localhost:\(port)/"), url != home else { return }
    home = url
    failure = nil
    view.load(URLRequest(url: url))
  }

  func reload() {
    failure = nil
    if view.url == nil, let home { view.load(URLRequest(url: home)) } else { view.reload() }
  }

  /// Où l'on se trouve dans l'app, sans son adresse.
  var place: String {
    guard let url = view.url, url.host() == "localhost" else { return "/" }
    return url.path().isEmpty ? "/" : url.path()
  }

  /// Ce que montre l'écran, pour l'agent.
  func capture() async throws -> Capture {
    let (page, screen) = (place, view.bounds.size)
    // Sous les barres, la page n'est pas dessinée : ces bandes vides finiraient en noir dans l'image.
    let seen = WKSnapshotConfiguration()
    seen.rect = view.bounds.inset(by: view.safeAreaInsets)
    return Capture(image: try await view.takeSnapshot(configuration: seen), page: page, screen: screen)
  }

  private func fail(_ error: any Error) {
    let error = error as NSError
    // Une page remplacée par la suivante n'est pas une panne, ni un fichier remis à une autre app.
    if error.domain == NSURLErrorDomain, error.code == NSURLErrorCancelled { return }
    if error.domain == "WebKitErrorDomain", error.code == 102 { return }
    failure = Failure("app_unreachable", detail: error.localizedDescription)
  }
}

extension Browser: WKNavigationDelegate {
  func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction) async -> WKNavigationActionPolicy {
    guard action.navigationType == .linkActivated, let url = action.request.url, url.host() != "localhost", url.scheme != "about", url.scheme != "blob" else { return .allow }
    // Un lien vers le reste du web s'ouvre dans Safari : ici, c'est l'app que l'on regarde.
    await UIApplication.shared.open(url)
    return .cancel
  }

  func webView(_ webView: WKWebView, didStartProvisionalNavigation navigation: WKNavigation!) { failure = nil }
  func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: any Error) { fail(error) }
  func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: any Error) { fail(error) }
  func webViewWebContentProcessDidTerminate(_ webView: WKWebView) { reload() }
}

extension Browser: WKUIDelegate {
  /// Un lien qui demande un nouvel onglet s'ouvre à la place de la page.
  func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration, for action: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? {
    webView.load(action.request)
    return nil
  }

  func webView(_ webView: WKWebView, runJavaScriptAlertPanelWithMessage message: String, initiatedByFrame frame: WKFrameInfo) async {
    _ = await ask(message, [("OK", .default, true)], otherwise: true)
  }

  func webView(_ webView: WKWebView, runJavaScriptConfirmPanelWithMessage message: String, initiatedByFrame frame: WKFrameInfo) async -> Bool {
    await ask(message, [("Annuler", .cancel, false), ("OK", .default, true)], otherwise: false)
  }

  private func ask(_ message: String, _ answers: [(String, UIAlertAction.Style, Bool)], otherwise: Bool) async -> Bool {
    var top = view.window?.rootViewController
    while let next = top?.presentedViewController { top = next }
    guard let top, !(top is UIAlertController) else { return otherwise }
    return await withCheckedContinuation { waiting in
      let alert = UIAlertController(title: nil, message: message, preferredStyle: .alert)
      for (title, style, value) in answers { alert.addAction(UIAlertAction(title: title, style: style) { _ in waiting.resume(returning: value) }) }
      top.present(alert, animated: true)
    }
  }
}

/// Ce que gardent les apps sur l'iPhone (connexion, préférences) : à part pour chaque projet, car toutes ont
/// la même adresse, `localhost`.
enum SiteMemory {
  /// Huit octets pour le serveur, huit pour le projet : tout ce qui vient d'un serveur se retrouve.
  static func id(_ server: String, _ project: String) -> UUID {
    let bytes = mark(server) + mark(project)
    return bytes.withUnsafeBufferPointer { NSUUID(uuidBytes: $0.baseAddress) as UUID }
  }

  @MainActor static func forget(_ server: String) async {
    // WebKit fait planter l'app si on lui demande ses données avant de l'avoir éveillé.
    _ = WKWebsiteDataStore.default()
    let mine = mark(server)
    for id in await WKWebsiteDataStore.allDataStoreIdentifiers where withUnsafeBytes(of: id.uuid, { Array($0.prefix(8)) }) == mine {
      try? await WKWebsiteDataStore.remove(forIdentifier: id)
    }
  }

  private static func mark(_ text: String) -> [UInt8] { Array(SHA256.hash(data: Data(text.utf8)).prefix(8)) }
}
