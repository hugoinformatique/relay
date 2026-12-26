import Foundation

/// Notes d'une version : celles livrées avec l'app (releases/notes.json) et celles que le manifeste de mise à
/// jour annonce. Le choix des versions à montrer est le même que sur le Mac.
public struct ReleaseNotes: Decodable, Hashable, Sendable {
  public struct Item: Decodable, Hashable, Sendable {
    public enum Kind: String, Decodable, Hashable, Sendable, CaseIterable { case new, better, fixed, security }
    public enum Platform: String, Decodable, Hashable, Sendable { case mac, iphone }

    public var kind: Kind
    public var on: [Platform]
    public var title: String
    public var body: String
  }

  public var version: String
  public var date: String
  public var title: String
  public var items: [Item]

  /// Vide si le fichier est illisible : l'app s'ouvre sans rien annoncer.
  public static func list(_ file: Data) -> [ReleaseNotes] {
    (try? JSONDecoder().decode([ReleaseNotes].self, from: file)) ?? []
  }

  /// Les seuls éléments de l'iPhone.
  private var here: ReleaseNotes? {
    var copy = self
    copy.items = items.filter { $0.on.contains(.iphone) }
    return copy.items.isEmpty ? nil : copy
  }

  private static func isOlder(_ version: String, than other: String) -> Bool {
    AppRelease(version: other).isNewer(than: version) == true
  }

  /// Ce qu'il y a à montrer au lancement, la plus récente d'abord. Sans mémoire, un serveur déjà relié dit
  /// que l'app servait avant : sinon c'est une première installation, et rien ne s'ouvre.
  public static func unseen(current: String, seen: String?, configured: Bool, in releases: [ReleaseNotes]) -> [ReleaseNotes] {
    guard let latest = releases.first(where: { $0.version == current })?.here else { return [] }
    guard let seen else { return configured ? [latest] : [] }
    guard isOlder(seen, than: current) else { return [] }
    return [latest] + releases.filter { isOlder(seen, than: $0.version) && isOlder($0.version, than: current) }.compactMap(\.here)
  }

  /// La version installée et les précédentes, pour qui veut les relire.
  public static func history(current: String, in releases: [ReleaseNotes]) -> [ReleaseNotes] {
    releases.filter { !isOlder(current, than: $0.version) }.compactMap(\.here)
  }

  // Le manifeste vient du réseau : tout ce qui sort de la forme attendue l'écarte en entier.

  /// Notes de `version` annoncées par le manifeste, `nil` si elles ne sont pas exactement lisibles.
  public static func announced(_ notes: String?, version: String) -> ReleaseNotes? {
    guard let notes, notes.utf16.count <= 20_000,
      let release = try? JSONDecoder().decode(ReleaseNotes.self, from: Data(notes.utf8)),
      release.version == version, AppRelease.numbers(version) != nil,
      release.date.wholeMatch(of: /\d{4}-\d{2}-\d{2}/) != nil,
      isLine(release.title, 100), (1...30).contains(release.items.count),
      release.items.allSatisfy({ (1...2).contains($0.on.count) && isLine($0.title, 60) && isLine($0.body, 160) })
    else { return nil }
    return release
  }

  /// Texte seul, borné, sans caractère de commande ni sens d'écriture forcé.
  private static func isLine(_ text: String, _ longest: Int) -> Bool {
    !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && text.utf16.count <= longest
      && !text.unicodeScalars.contains { [.control, .format, .lineSeparator, .paragraphSeparator].contains($0.properties.generalCategory) }
  }
}
