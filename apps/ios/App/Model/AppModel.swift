import RelayKit
import SwiftUI
import WidgetKit

enum AppTab: String, Hashable { case agents, projects, pulls, usage }

enum Route: Hashable {
  case session(String)
  case subagent(session: String, id: String, name: String)
  case project(String)
  case pull(project: String, number: Int)
  /// Modifications à relire, dans le projet ou dans la copie d'une session.
  case review(project: String, folder: String?, session: String?)
  case today
  case routines
  case routine(String)
  case issue(project: String, number: Int)
}

enum Sheet: Identifiable, Hashable {
  case newSession(folder: String?, draft: String)
  case settings
  case pairing(PairingLink)
  /// Un serveur qui s'est présenté de lui-même.
  case found(PairingLink)
  case scanner

  var id: Int {
    switch self {
    case .newSession: 0
    case .settings: 1
    case .pairing: 2
    case .scanner: 3
    case .found: 4
    }
  }
}

/// L'app entière : les serveurs reliés, celui que l'on regarde, et l'écran affiché.
@Observable final class AppModel {
  static let shared = AppModel()

  private(set) var servers: [Server] = Vault.servers
  private(set) var store: ServerStore?
  var tab = AppTab.agents
  var paths: [AppTab: [Route]] = [:]
  var sheet: Sheet?
  let doorbell = Doorbell()
  let update = UpdateWatch()
  let news = News()
  /// Ce qui vient d'échouer, à dire en bas de l'écran.
  var trouble: Failure?
  /// L'app est verrouillée tant que Face ID n'a pas répondu.
  var isLocked = Choice.isOn(LockChoice.key, default: false)

  private init() {
    let chosen = Vault.shared.string(forKey: Choice.current)
    if chosen == Server.demo.id { store = ServerStore(.demo) } else if let server = servers.first(where: { $0.id == chosen }) ?? servers.first { open(server) }
  }

  func open(_ server: Server) {
    guard store?.server != server else { return }
    store?.stop()
    store = ServerStore(server)
    paths = [:]
    if Vault.shared.string(forKey: Choice.current) != server.id {
      // Les widgets ne doivent pas prêter à ce serveur ce que l'autre avait répondu.
      Vault.shared.set(server.id, forKey: Choice.current)
      forget()
    }
    store?.start()
  }

  private func forget() {
    Snapshot.live = nil
    Snapshot.quotas = []
    WidgetCenter.shared.reloadAllTimelines()
  }

  func added(_ server: Server) {
    servers = Vault.servers
    open(server)
    tab = .agents
  }

  /// L'app n'attend un serveur que si l'on en cherche un.
  var isSeeking: Bool { !isLocked && (store == nil || sheet == .scanner) }

  /// Un serveur s'est présenté : le proposer, sauf s'il est déjà relié, écarté, ou si l'on fait autre chose.
  func offered() {
    guard isSeeking, sheet == nil || sheet == .scanner else { return }
    let known = Set(servers.map(\.fingerprint)).union(doorbell.declined)
    if let link = doorbell.offers.first(where: { !known.contains($0.fingerprint) }) {
      Haptics.notch()
      sheet = .found(link)
    }
  }

  func remove(_ server: Server) async {
    // Le serveur oublie cet iPhone s'il répond ; sinon l'accès se révoque depuis le Mac.
    if !server.isDemo, let api = Access.api(server) { try? await api.revoke(device: server.id) }
    await Island.end(server.id)
    Vault.remove(server.id)
    await SiteMemory.forget(server.id)
    servers = Vault.servers
    if store?.server.id == server.id {
      store?.stop()
      store = nil
      paths = [:]
      if let next = servers.first { open(next) } else {
        Vault.shared.removeObject(forKey: Choice.current)
        forget()
      }
    }
    // La montre ne doit pas garder les sessions d'un serveur retiré.
    await WatchDesk.shared.publish()
  }

  func go(to place: Place) {
    let id = switch place { case .session(let server, _), .server(let server), .usage(let server), .newSession(let server): server }
    if id == Server.demo.id { if store?.server.isDemo != true { return } } else if let server = servers.first(where: { $0.id == id }) { open(server) }
    guard store != nil else { return }
    sheet = nil
    switch place {
    case .session(_, let session): show(session: session)
    case .server: (tab, paths[.agents]) = (.agents, [])
    case .usage: tab = .usage
    case .newSession: sheet = .newSession(folder: nil, draft: "")
    }
  }

  func showToday() {
    sheet = nil
    (tab, paths[.agents]) = (.agents, [.today])
  }

  /// Une conversation passée repart dans une nouvelle session.
  func reopen(_ conversation: OpenConversation, in store: ServerStore) async {
    guard let session = await attempt({ try await store.api.open(conversation: conversation) }) else { return }
    await store.read(.sessions)
    show(session: session.id)
  }

  func toggle(_ routine: Routine, in store: ServerStore) async {
    var settings = routine.settings
    settings.enabled.toggle()
    await attempt { _ = try await store.api.update(routine: routine.id, settings) }
    await store.read(.routines)
  }

  func show(session: String) {
    tab = .agents
    paths[.agents] = [.session(session)]
  }

  func receive(_ url: URL) {
    if let place = Place(url) { return go(to: place) }
    do throws(PairingLink.Refusal) { sheet = .pairing(try PairingLink(url.absoluteString)) } catch { trouble = Failure(pairing: error) }
  }

  /// Demande laissée par un raccourci ou un bouton du centre de contrôle.
  func takePending() {
    guard let text = Vault.shared.string(forKey: Place.pendingKey), let place = URL(string: text).flatMap(Place.init) else { return }
    Vault.shared.removeObject(forKey: Place.pendingKey)
    go(to: place)
  }

  /// Lance une action et dit ce qui a échoué, au même endroit pour toute l'app.
  @discardableResult func attempt<T>(_ action: () async throws -> T) async -> T? {
    do { return try await action() } catch is CancellationError { return nil } catch {
      Haptics.failure()
      trouble = error as? Failure ?? Failure("offline", detail: error.localizedDescription)
      return nil
    }
  }
}

enum LockChoice { static let key = "lockApp" }

extension Failure {
  init(pairing refusal: PairingLink.Refusal) {
    self = switch refusal {
    case .notRelay: Failure("not_relay")
    case .newer: Failure("link_newer")
    case .damaged: Failure("link_damaged")
    }
  }
}
