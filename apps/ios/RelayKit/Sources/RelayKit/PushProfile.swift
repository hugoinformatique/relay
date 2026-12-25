import Foundation

extension PushEnvironment {
  /// Le service d'Apple ouvert à une app, d'après le profil de signature qu'elle embarque : essai pour Xcode,
  /// réel pour TestFlight et l'App Store, qui n'en embarquent pas. `nil` : un profil sans droit aux envois.
  public static func allowed(byProfile profile: Data?) -> Self? {
    guard let profile else { return .production }
    // Le profil est un plist lisible, enveloppé dans une signature.
    let text = String(decoding: profile, as: UTF8.self)
    guard let key = text.range(of: "<key>aps-environment</key>") else { return nil }
    return text[key.upperBound...].prefix(80).contains("development") ? .sandbox : .production
  }
}
