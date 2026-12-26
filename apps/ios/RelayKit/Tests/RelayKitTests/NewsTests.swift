import Foundation
import Testing
@testable import RelayKit

/// Le fichier que l'app embarque, à la racine du dépôt.
private func bundled() throws -> Data {
  let path = ProcessInfo.processInfo.environment["RELAY_NOTES"].map { URL(filePath: $0) }
    ?? URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
      .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().appending(path: "releases/notes.json")
  return try Data(contentsOf: path)
}

private func release(_ version: String, on: [ReleaseNotes.Item.Platform] = [.iphone]) -> ReleaseNotes {
  ReleaseNotes(version: version, date: "2026-01-01", title: "Essai", items: [.init(kind: .new, on: on, title: "Essai", body: "Essai.")])
}

private let releases = [release("0.6.0"), release("0.5.0", on: [.mac]), release("0.4.0"), release("0.3.0")]

private func versions(_ current: String, _ seen: String?, configured: Bool = true) -> [String] {
  ReleaseNotes.unseen(current: current, seen: seen, configured: configured, in: releases).map(\.version)
}

@Suite struct NewsTests {
  @Test func theRealFileIsReadable() throws {
    let all = ReleaseNotes.list(try bundled())
    let first = try #require(all.first { $0.version == "0.4.0" })
    #expect(first.items.contains { $0.on == [.mac] })
    let shown = ReleaseNotes.unseen(current: "0.4.0", seen: nil, configured: true, in: all)
    #expect(shown.map(\.version) == ["0.4.0"])
    #expect(shown[0].items.allSatisfy { $0.on.contains(.iphone) })
  }

  @Test func aFirstInstallAnnouncesNothing() {
    #expect(versions("0.4.0", nil, configured: false) == [])
  }

  @Test func comingFromAVersionWithoutMemoryShowsTheCurrentOne() {
    #expect(versions("0.4.0", nil) == ["0.4.0"])
  }

  @Test func skippedVersionsFollowTheLatest() {
    // La 0.5.0 n'a rien pour l'iPhone : elle ne s'affiche pas.
    #expect(versions("0.6.0", "0.3.0") == ["0.6.0", "0.4.0"])
    #expect(versions("0.6.0", "0.6.0") == [])
    #expect(versions("0.4.0", "0.6.0") == [])
  }

  @Test func theManifestIsOnlyTrustedWhenExactlyShaped() {
    func manifest(version: String = "0.5.0", title: String = "Du neuf", kind: String = "new", body: String = "Texte.") -> String {
      #"{"version":"\#(version)","date":"2026-01-01","title":"\#(title)","items":[{"kind":"\#(kind)","on":["iphone"],"title":"A","body":"\#(body)"}]}"#
    }
    #expect(ReleaseNotes.announced(manifest(), version: "0.5.0")?.title == "Du neuf")
    let refused = [
      nil, "Corrections", "[]", manifest(version: "0.4.0"), manifest(kind: "promo"), manifest(title: #"a\u202Eb"#),
      manifest(body: String(repeating: "a", count: 161)), manifest(title: " "),
    ]
    for notes in refused { #expect(ReleaseNotes.announced(notes, version: "0.5.0") == nil, "\(notes ?? "rien")") }
  }

  @Test func theAnnouncedSentenceNeverSilencesTheVersion() throws {
    let file = Data(#"{"version":"0.5.0","notes":"illisible"}"#.utf8)
    let read = try JSONDecoder().decode(AppRelease.self, from: file)
    #expect(read.version == "0.5.0")
    #expect(read.summary == nil)
  }
}
