import RelayKit
import StoreKit
import UIKit

/// Annonce une version plus récente dans TestFlight. TestFlight ne dit rien à l'app : le numéro vient de la
/// dernière version publiée sur GitHub, la même que lit l'app Mac.
@Observable final class UpdateWatch {
  static let installed = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""

  /// Version à installer, tant que celle-ci est plus ancienne.
  private(set) var available: AppRelease?
  /// La fenêtre qui l'annonce est à l'écran.
  var isAnnounced = false
  private var lastLook: ContinuousClock.Instant?

  private static let source = URL(string: "https://github.com/hugoinformatique/relay/releases/latest/download/latest.json")!
  /// La fiche de Relay dans TestFlight, sinon TestFlight lui-même.
  private static let page = URL(string: "itms-beta://beta.itunes.apple.com/v1/app/6852122066")!
  private static let testFlight = URL(string: "https://testflight.apple.com")!
  private static let later = "updateLater"

  /// À l'ouverture de l'app, une fois par heure au plus. Un échec se tait : rien n'est cassé.
  func look() async {
    if let lastLook, ContinuousClock.now - lastLook < .seconds(3600) { return }
    guard let release = await latest() else { return }
    lastLook = .now
    guard release.isNewer(than: Self.installed) == true else { return }
    available = release
    isAnnounced = !isPostponed(release)
  }

  /// « Plus tard » vaut un jour, pour cette version seulement.
  func postpone() {
    guard let available else { return }
    UserDefaults.standard.set([available.version: Date.now.addingTimeInterval(86_400)], forKey: Self.later)
  }

  private func isPostponed(_ release: AppRelease) -> Bool {
    guard let until = UserDefaults.standard.dictionary(forKey: Self.later)?[release.version] as? Date else { return false }
    return until > .now
  }

  func open() async {
    if await UIApplication.shared.open(Self.page) { return }
    await UIApplication.shared.open(Self.testFlight)
  }

  private func latest() async -> AppRelease? {
    #if targetEnvironment(simulator)
    // Un simulateur n'a pas TestFlight : l'essai donne lui-même le numéro à annoncer.
    return ProcessInfo.processInfo.environment["RELAY_RELEASE"].map(AppRelease.init(version:))
    #else
    // Compilée chez soi, l'app ne se met pas à jour par TestFlight.
    guard case .verified(let copy) = try? await AppTransaction.shared, copy.environment == .sandbox else { return nil }
    let session = URLSession(configuration: .ephemeral)
    defer { session.finishTasksAndInvalidate() }
    guard let (data, answer) = try? await session.data(from: Self.source), (answer as? HTTPURLResponse)?.statusCode == 200 else { return nil }
    return try? JSONDecoder().decode(AppRelease.self, from: data)
    #endif
  }
}
