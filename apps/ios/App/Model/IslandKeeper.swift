import ActivityKit
import RelayKit
import SwiftUI
import UIKit

/// Tient l'activité en direct à jour : par l'app quand elle est ouverte, par le serveur le reste du temps.
/// C'est ici que le serveur apprend où joindre l'île de cet iPhone.
final class IslandKeeper {
  static let shared = IslandKeeper()

  private var last: [String: Live] = [:]
  private var ending: [String: Task<Void, Never>] = [:]
  private var watched: Set<String> = []
  private var alertToken: String?
  private var startToken: String?

  var isAllowed: Bool { ActivityAuthorizationInfo().areActivitiesEnabled }

  /// À l'ouverture : suit les activités que le serveur a pu lancer pendant que l'app était fermée.
  func start() {
    Task {
      for await token in Activity<AgentsAttributes>.pushToStartTokenUpdates {
        startToken = token.hex
        await register()
      }
    }
    Task { for await activity in Activity<AgentsAttributes>.activityUpdates { watch(activity) } }
    for activity in Activity<AgentsAttributes>.activities { watch(activity) }
  }

  func received(alertToken token: Data) {
    alertToken = token.hex
    Task { await register() }
  }

  // MARK: Affichage

  func show(_ live: Live, _ server: Server) async {
    let link = server.id
    defer { last[link] = live }
    guard Choice.isOn(Choice.island), isAllowed else { return }
    let shown = Island.activities(link)
    if live.isQuiet {
      guard !shown.isEmpty, ending[link] == nil else { return }
      await Island.update(live, link)
      // Le résultat reste lisible un moment, puis l'île se libère.
      ending[link] = Task {
        try? await Task.sleep(for: .seconds(90))
        if !Task.isCancelled { await Island.end(link, live: self.last[link] ?? live, after: 4 * 60) }
        ending[link] = nil
      }
      return
    }
    ending[link]?.cancel()
    ending[link] = nil
    if !shown.isEmpty {
      if last[link].map({ $0.isSame(as: live) }) != true { await Island.update(live, link) }
    } else if UIApplication.shared.applicationState == .active, let content = Island.content(live, link) {
      // iOS ne laisse lancer une activité que depuis une app ouverte, ou par un envoi du serveur.
      _ = try? Activity.request(attributes: AgentsAttributes(link: link), content: content, pushType: server.isDemo || Phone.isSimulator ? nil : .token)
    }
  }

  func hideAll() async {
    for activity in Activity<AgentsAttributes>.activities { await activity.end(nil, dismissalPolicy: .immediate) }
  }

  // MARK: Inscription auprès du serveur

  private func watch(_ activity: Activity<AgentsAttributes>) {
    guard activity.attributes.link != Server.demo.id, watched.insert(activity.id).inserted else { return }
    let started = Format.ms(.now)
    Task {
      for await token in activity.pushTokenUpdates {
        try? await Access.api(activity.attributes.link)?.showing(PushActivity(startedAtMs: started, token: token.hex))
      }
    }
    Task {
      for await state in activity.activityStateUpdates where state == .ended || state == .dismissed {
        // Une autre activité a pu prendre la suite : ne pas l'effacer.
        if Island.activities(activity.attributes.link).isEmpty {
          try? await Access.api(activity.attributes.link)?.showing(PushActivity(startedAtMs: started))
        }
        return
      }
    }
  }

  /// Dit à chaque serveur comment joindre cet iPhone, et pour quoi.
  func register() async {
    guard alertToken != nil || startToken != nil, let bundle = Bundle.main.bundleIdentifier else { return }
    let preferences = PushPreferences(
      activity: Choice.isOn(Choice.island) && isAllowed, asks: Choice.isOn(Choice.asks), done: Choice.isOn(Choice.done), limits: Choice.isOn(Choice.limits))
    for server in Vault.servers {
      guard let secrets = Vault.secrets(server.id), let api = Access.api(server) else { continue }
      try? await api.register(PushDevice(
        alertToken: alertToken, bundle: bundle, environment: Phone.pushEnvironment, preferences: preferences, sealKey: secrets.sealKey, startToken: startToken))
    }
    if let store = AppModel.shared.store { await store.read(.push) }
  }
}

nonisolated extension Data {
  var hex: String { map { String(format: "%02x", $0) }.joined() }
}

nonisolated extension Live {
  /// Rien de visible n'a changé : inutile de réveiller l'île.
  func isSame(as other: Live) -> Bool {
    var (one, two) = (self, other)
    (one.atMs, two.atMs) = (0, 0)
    return one == two
  }
}

/// Cet iPhone.
enum Phone {
  static var isSimulator: Bool {
    #if targetEnvironment(simulator)
    true
    #else
    false
    #endif
  }

  /// Le service d'Apple qui correspond à la signature de cette copie : essai pour Xcode, réel pour
  /// TestFlight et l'App Store, qui n'embarquent pas de profil.
  static let pushEnvironment: PushEnvironment = {
    guard let url = Bundle.main.url(forResource: "embedded", withExtension: "mobileprovision"), let data = try? Data(contentsOf: url) else { return .production }
    let text = String(decoding: data, as: UTF8.self)
    guard let key = text.range(of: "<key>aps-environment</key>") else { return .production }
    return text[key.upperBound...].prefix(80).contains("development") ? .sandbox : .production
  }()
}
