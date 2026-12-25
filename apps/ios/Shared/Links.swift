import Foundation

/// Adresses internes : un appui sur l'île, un widget ou une notification mène au bon écran.
nonisolated enum Place: Hashable, Sendable {
  case session(server: String, id: String)
  case server(String)
  case usage(String)
  case newSession(String)

  /// Où un raccourci laisse sa demande, le temps que l'app s'ouvre.
  static let pendingKey = "pendingPlace"
  static let pendingName = Notification.Name("RelayPendingPlace")

  var url: URL {
    var parts = URLComponents()
    (parts.scheme, parts.host) = ("relay", "open")
    let (server, extra): (String, [URLQueryItem]) = switch self {
    case .session(let server, let id): (server, [URLQueryItem(name: "session", value: id)])
    case .server(let server): (server, [])
    case .usage(let server): (server, [URLQueryItem(name: "view", value: "usage")])
    case .newSession(let server): (server, [URLQueryItem(name: "view", value: "new")])
    }
    parts.queryItems = [URLQueryItem(name: "server", value: server)] + extra
    return parts.url ?? URL(filePath: "/")
  }

  init?(_ url: URL) {
    guard url.scheme == "relay", url.host() == "open", let items = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems else { return nil }
    func value(_ name: String) -> String? { items.first { $0.name == name }?.value }
    guard let server = value("server") else { return nil }
    if let session = value("session") { self = .session(server: server, id: session) } else {
      switch value("view") {
      case "usage": self = .usage(server)
      case "new": self = .newSession(server)
      default: self = .server(server)
      }
    }
  }
}
