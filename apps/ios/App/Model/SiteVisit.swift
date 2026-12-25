import Foundation
import RelayKit

/// Une app en développement regardée sur l'iPhone : sa page, et les ports ouverts le temps de la visite.
@Observable final class SiteVisit: Identifiable {
  var site: Site { didSet { if site != oldValue { start() } } }
  let browser: Browser
  /// Session d'où l'on vient : c'est elle qui reçoit la capture.
  let session: Session?
  private(set) var failure: Failure?
  @ObservationIgnored private var doors: [Int: SiteDoor] = [:]
  @ObservationIgnored private var last: Task<Void, Never>?
  @ObservationIgnored private let store: ServerStore
  @ObservationIgnored private let api: RelayAPI

  init(_ site: Site, session: Session? = nil, store: ServerStore) {
    (self.site, self.session, self.store) = (site, session, store)
    browser = Browser(server: store.server.id, project: site.projectId)
    // Une page ouvre une connexion par fichier : elles ne doivent pas attendre celles de l'app.
    api = Access.api(store.server, connections: 32) ?? store.api
  }

  var trouble: Failure? { failure ?? browser.failure }

  /// Les pages du même projet : une par copie de travail, le plus souvent.
  var pages: [Site] { store.sites.filter { $0.projectId == site.projectId && ($0.page || $0 == site) } }
  /// Les agents à qui montrer cette page.
  var listeners: [Session] { session.map { [$0] } ?? store.sessions(around: site) }

  /// iOS reprend les ports d'une app endormie : ils se rendent en partant, et se rouvrent au retour.
  func start() { then { await self.enter() } }
  func stop() { then { await self.leave() } }

  func retry() async {
    start()
    await last?.value
  }

  /// L'une après l'autre : un départ suivi d'un retour ne doit pas fermer ce qui vient de s'ouvrir.
  private func then(_ step: @escaping @MainActor () async -> Void) {
    last = Task { [last] in
      await last?.value
      await step()
    }
  }

  private func enter() async {
    failure = nil
    do { browser.open(port: try await door(site.port).open()) } catch {
      failure = error as? Failure ?? Failure("site_port_unavailable")
      return
    }
    if browser.failure != nil { browser.reload() }
    // Une page appelle souvent l'API lancée à côté d'elle, par `localhost` et son numéro.
    for other in store.sites where other.folder == site.folder && other.port != site.port { _ = try? await door(other.port).open(exactly: true) }
  }

  private func door(_ port: Int) -> SiteDoor {
    let door = doors[port] ?? SiteDoor(port, api: api)
    doors[port] = door
    return door
  }

  private func leave() async { for door in doors.values { await door.close() } }

  /// Une capture de la page rejoint le message en cours, dans la conversation de l'agent.
  func show(to session: Session) async throws {
    let conversation = store.conversation(session.id)
    let place = browser.place
    try await conversation.attach(browser.picture())
    if conversation.draft.isEmpty { conversation.draft = "Sur la page \(place) : " }
  }
}
