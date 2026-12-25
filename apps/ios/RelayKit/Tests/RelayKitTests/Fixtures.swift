import Foundation
@testable import RelayKit

/// Vraies réponses de l'agent, enregistrées par `scripts/record.py`.
enum Fixtures {
  static let folder: URL = {
    if let path = ProcessInfo.processInfo.environment["RELAY_DEMO"] { return URL(filePath: path) }
    return URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
      .deletingLastPathComponent().deletingLastPathComponent().appending(path: "Demo")
  }()

  static func data(_ name: String) throws -> Data { try Data(contentsOf: folder.appending(path: "\(name).json")) }
  static func load<T: Decodable>(_ name: String, _ type: T.Type = T.self) throws -> T { try RelayAPI.decode(from: data(name)) }
  static var names: [String] {
    (try? FileManager.default.contentsOfDirectory(atPath: folder.path()))?.compactMap { $0.hasSuffix(".json") ? String($0.dropLast(5)) : nil }.sorted() ?? []
  }
}
