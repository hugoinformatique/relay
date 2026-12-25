#if canImport(CryptoKit)
import CryptoKit
import Foundation
import Testing
@testable import RelayKit

/// Ce que seul un système Apple sait vérifier. La liaison demande `scripts/fake-agent.mjs` et son lien.
@Suite(.serialized) struct AppleTests {
  @Test func sealsAndOpens() throws {
    let key = Seal.newKey()
    let seal = try #require(Seal(base64: key))
    let live = try Fixtures.load("live", Live.self)
    let closed = try seal.close(live)
    #expect(try seal.open(closed) as Live == live)
    #expect(throws: (any Error).self) { try #require(Seal(base64: Seal.newKey())).open(closed) as Live }
  }

  /// Scellé par l'agent (`crates/relay-agent/src/push/seal.rs`), ouvert ici.
  @Test func opensWhatTheAgentSeals() throws {
    let seal = try #require(Seal(base64: Data(repeating: 7, count: 32).base64EncodedString()))
    let sealed = "gIGJa8gvlTTZoin53mkPt1vxRJI3H2ve55E5VyzwuFy1h3FzqGPx3h3hVKPC9KyOc7hSsINQ"
    #expect(String(decoding: try seal.open(sealed) as Data, as: UTF8.self) == "Autoriser « npm test » ?")
  }

  private static let link = ProcessInfo.processInfo.environment["RELAY_LINK"]

  @Test(.enabled(if: link != nil)) func talksToAPinnedServer() async throws {
    let link = try PairingLink(#require(Self.link))
    let wrong = PinnedWire(host: link.host, port: link.port, fingerprint: String(repeating: "0", count: 64), token: nil)
    await #expect(throws: Failure.self) { try await RelayAPI(wrong).claim(code: link.code, device: "Essai") }
    let first = RelayAPI(PinnedWire(host: link.host, port: link.port, fingerprint: link.fingerprint, token: nil))
    let access = try await first.claim(code: link.code, device: "Essai")
    let api = RelayAPI(PinnedWire(host: link.host, port: link.port, fingerprint: link.fingerprint, token: access.token))
    #expect(try await !api.sessions().isEmpty)
    let events = try await api.events()
    guard case .text(let text) = try await events.receive() else { throw Failure("invalid_response") }
    #expect(text.contains("sessions"))
    try await events.ping()
    events.close()
    do { _ = try await first.sessions() } catch let failure as Failure { #expect(failure.code == "unauthorized") }
  }
}
#endif
