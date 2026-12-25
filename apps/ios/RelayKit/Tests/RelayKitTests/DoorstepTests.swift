import Foundation
import Testing

@testable import RelayKit

struct DoorstepTests {
  private let mark = String(repeating: "ab", count: 32)

  private func line(_ host: String, end: String = "\n") -> Data {
    Data("relay://pair?v=1&host=\(host)&port=7410&fp=\(mark)&code=0A1B2C3D4E&name=mon-serveur\(end)".utf8)
  }

  @Test func aServerOfTheNetworkIsRecognized() throws {
    let link = try #require(Doorstep.offer(line("100.64.0.9")))
    #expect(link.name == "mon-serveur" && link.host == "100.64.0.9" && link.code == "0A1B2C3D4E")
  }

  /// Un programme du réseau ne doit pas envoyer l'app vers une adresse quelconque.
  @Test(arguments: ["192.168.1.4", "100.63.0.1", "100.128.0.1", "8.8.8.8", "127.0.0.1", "exemple.fr"])
  func anAddressOutsideTailscaleIsIgnored(host: String) { #expect(Doorstep.offer(line(host)) == nil) }

  @Test func anIncompleteOrEndlessMessageIsIgnored() {
    #expect(Doorstep.offer(line("100.64.0.9", end: "")) == nil)
    #expect(Doorstep.offer(line("100.64.0.9", end: String(repeating: "x", count: 1024) + "\n")) == nil)
    #expect(Doorstep.offer(Data()) == nil)
    #expect(Doorstep.offer(Data([0xFF, 0xFE, 0x0A])) == nil)
  }

  @Test(arguments: [("0.3.0", "0.2.0", true), ("0.10.0", "0.9.9", true), ("1.0.0", "1.0.0", false), ("0.2.0", "0.3.0", false)])
  func versionsCompareByNumber(latest: String, installed: String, newer: Bool) {
    #expect(AppRelease(version: latest).isNewer(than: installed) == newer)
  }

  @Test(arguments: ["", "1.0", "1.0.0-beta", "1..0", "a.b.c", "1.-2.0"])
  func anUnreadableVersionAnnouncesNothing(version: String) {
    #expect(AppRelease(version: version).isNewer(than: "0.1.0") == nil)
    #expect(AppRelease(version: "9.0.0").isNewer(than: version) == nil)
  }

  @Test func theFileOfTheMacUpdaterIsRead() throws {
    let file = Data(#"{"version":"0.3.0","notes":"","platforms":{"darwin-aarch64":{"signature":"x","url":"https://example.com"}}}"#.utf8)
    #expect(try JSONDecoder().decode(AppRelease.self, from: file).version == "0.3.0")
  }
}
