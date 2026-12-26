import Foundation
import Testing
@testable import RelayKit

/// Les modèles face à de vraies réponses : rien ne se perd à la lecture ni à l'écriture.
@Suite struct ContractTests {
  static func kind(_ name: String) -> (any Codable.Type)? {
    switch name {
    case "sessions": [Session].self
    case "projects": [Project].self
    case "tools": [Tool].self
    case "assistants": [Assistant].self
    case "devices": [Device].self
    case "commands": [ChatCommand].self
    case "health": Health.self
    case "accounts": Accounts.self
    case "usage": Usage.self
    case "pulls": Pulls.self
    case "push": PushStatus.self
    case "ports": [Site].self
    case "routines": [Routine].self
    case "prompts": [SavedPrompt].self
    case "points": Points.self
    case "point": PointDetail.self
    case "search": SearchResults.self
    case "digest": DayDigest.self
    case "issues": Issues.self
    case _ where name.hasPrefix("issue-"): IssueDetail.self
    case _ where name.hasPrefix("live"): Live.self
    case _ where name.hasPrefix("chat-"): Chat.self
    case _ where name.hasPrefix("project-"): ProjectDetail.self
    case _ where name.hasPrefix("graph-"): Graph.self
    case _ where name.hasPrefix("branches-"): [Branch].self
    case _ where name.hasPrefix("pull-"): PullDetail.self
    default: nil
    }
  }

  @Test(arguments: Fixtures.names.filter { kind($0) != nil })
  func readsWhatTheAgentSends(name: String) throws {
    let type = try #require(Self.kind(name))
    let data = try Fixtures.data(name)
    func check<T: Codable>(_ type: T.Type) throws {
      let value = try RelayAPI.decode(type, from: data)
      let again = try JSONSerialization.jsonObject(with: RelayAPI.encoder.encode(value))
      let expected = try JSONSerialization.jsonObject(with: data)
      #expect(Self.plain(again) == Self.plain(expected))
      #expect(!String(describing: value).contains(".unknown,"))
    }
    try check(type)
  }

  @Test func thereIsSomethingToRead() { #expect(Fixtures.names.count > 30) }

  /// Texte trié, sans les champs absents : `null` et « pas de champ » se valent.
  static func plain(_ value: Any) -> String {
    switch value {
    case let map as [String: Any]:
      "{" + map.filter { !($0.value is NSNull) }.sorted { $0.key < $1.key }.map { "\($0.key):\(plain($0.value))" }.joined(separator: ",") + "}"
    case let list as [Any]: "[" + list.map(plain).joined(separator: ",") + "]"
    case let number as NSNumber: "\(number.doubleValue)"
    default: "\(value)"
    }
  }

  @Test func aNewerAgentDoesNotBreakTheApp() throws {
    let event = try RelayAPI.decode(ServerEvent.self, from: Data(#"{"type":"changed","topic":"weather","id":null}"#.utf8))
    guard case .changed(let changed) = event else { Issue.record("mauvais cas"); return }
    #expect(changed.topic == .unknown)
    #expect(try RelayAPI.decode(ServerEvent.self, from: Data(#"{"type":"party"}"#.utf8)) == .unknown)
  }

  @Test func repliesAreWrittenAsTheAgentReadsThem() throws {
    func text(_ reply: ChatReply) throws -> String {
      let encoder = JSONEncoder()
      encoder.outputFormatting = .sortedKeys
      return String(decoding: try encoder.encode(reply), as: UTF8.self)
    }
    #expect(try text(.choice(.init(id: "allow"))) == #"{"id":"allow","type":"choice"}"#)
    #expect(try text(.answers(.init(answers: ["q0": ["9h"]]))) == #"{"answers":{"q0":["9h"]},"type":"answers"}"#)
    #expect(try text(.dismiss) == #"{"type":"dismiss"}"#)
  }
}
