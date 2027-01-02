import Foundation

/// Langue affichée : celle que le système a retenue pour l'app parmi celles qu'elle propose. iOS permet d'en changer pour Merja seule.
public enum Tongue: String, Sendable, CaseIterable {
  case fr, en, ar

  /// Impose une langue le temps d'un test.
  @TaskLocal public static var forced: Tongue?

  public static var current: Tongue { forced ?? system }

  /// Région de l'appareil : un Britannique n'écrit pas ses dates comme un Américain, ni un Marocain comme un Égyptien.
  private var region: String {
    switch self {
    case .fr: "FR"
    case .en: Locale.current.region?.identifier ?? "US"
    case .ar: Locale.current.region?.identifier ?? "SA"
    }
  }

  /// Format des dates et des nombres. En arabe, toujours les chiffres 0 à 9 et le calendrier grégorien : ce sont ceux
  /// des terminaux, des commits et des sites autour.
  public var locale: Locale { Locale(identifier: "\(rawValue)_\(region)\(self == .ar ? "@calendar=gregorian;numbers=latn" : "")") }

  /// La langue et sa région, comme les nomment les voix du système : « fr-FR ».
  public var voice: String { "\(rawValue)-\(region)" }

  public var isRightToLeft: Bool { self == .ar }

  /// Sous Linux et macOS, où ne tournent que les tests, aucune app ne propose de langue.
  #if os(Linux) || os(macOS)
    private static let system = Tongue.fr
  #else
    private static let own = Bundle.main.preferredLocalizations.lazy.compactMap { Tongue(rawValue: String($0.prefix(2))) }.first ?? .en
    private static let isExtension = Bundle.main.bundleURL.pathExtension == "appex"
    /// L'île, les widgets et les notifications parlent la langue de l'app. iOS leur donne la sienne : un iPhone en anglais
    /// où Merja seule est en français montrait une île anglaise. Elle se relit à chaque fois, l'app peut en changer sans eux.
    private static var system: Tongue { isExtension ? noted(in: shelf) ?? own : own }
    nonisolated(unsafe) private static let shelf = (Bundle.main.object(forInfoDictionaryKey: "MerjaGroup") as? String).flatMap { UserDefaults(suiteName: $0) }
  #endif

  /// L'app note sa langue pour ses extensions. Rend « vrai » si elle a changé : ce qu'elles montrent est à refaire.
  public static func note(in shelf: UserDefaults) -> Bool {
    guard noted(in: shelf) != current else { return false }
    shelf.set(current.rawValue, forKey: "language")
    return true
  }

  static func noted(in shelf: UserDefaults?) -> Tongue? { shelf?.string(forKey: "language").flatMap(Tongue.init) }

  /// Forme à employer pour ce nombre, selon les règles de la langue (CLDR).
  func form(_ count: Int) -> String {
    switch self {
    case .fr: abs(count) < 2 ? "one" : "other"
    case .en: abs(count) == 1 ? "one" : "other"
    case .ar:
      switch (abs(count), abs(count) % 100) {
      case (1, _): "one"
      case (2, _): "two"
      case (_, 3...10): "few"
      case (_, 11...99): "many"
      // Zéro compris : nos phrases écrivent le nombre.
      default: "other"
      }
    }
  }

  // MARK: Tables

  struct Table: Decodable, Sendable {
    var phrases: [String: String] = [:]
    /// Par forme : « one », « other »…
    var plurals: [String: [String: String]] = [:]
  }

  /// Chacune se lit à la première demande : les autres langues ne servent qu'aux tests.
  private static let english = load(.en)
  private static let arabic = load(.ar)

  var table: Table {
    switch self {
    case .fr: Table()
    case .en: Self.english
    case .ar: Self.arabic
    }
  }

  /// Une table par partie de l'app. Le français n'en a pas : il est dans le code.
  private static func load(_ tongue: Tongue) -> Table {
    ["kit", "views", "app"].reduce(into: Table()) { all, part in
      guard let url = Bundle.module.url(forResource: "\(tongue.rawValue).\(part)", withExtension: "json"),
        let data = try? Data(contentsOf: url), let table = try? JSONDecoder().decode(Table.self, from: data)
      else { return }
      all.phrases.merge(table.phrases) { first, _ in first }
      all.plurals.merge(table.plurals) { first, _ in first }
    }
  }
}

/// Une phrase écrite en français dans le code. Ses valeurs deviennent « %@ » dans la clé qui sert à la traduire.
/// Seule une phrase littérale convient : un texte calculé ne se traduit pas, et ne compile pas ici.
public struct Phrase: ExpressibleByStringInterpolation, Sendable {
  let template: String
  let values: [String]

  public init(stringLiteral value: String) { (template, values) = (value, []) }
  public init(stringInterpolation parts: StringInterpolation) { (template, values) = (parts.template, parts.values) }

  /// Un nom précédé de son nombre.
  init(counted name: String, _ count: Int) { (template, values) = ("%@\u{a0}\(name)", [String(count)]) }

  public struct StringInterpolation: StringInterpolationProtocol {
    var template = ""
    var values: [String] = []

    public init(literalCapacity: Int, interpolationCount: Int) {}
    public mutating func appendLiteral(_ literal: String) { template += literal }
    public mutating func appendInterpolation(_ value: some CustomStringConvertible) {
      template += "%@"
      values.append(value.description)
    }
  }

  /// Une espace insécable ne change pas la phrase : les tables n'en ont pas.
  var key: String { template.replacingOccurrences(of: "\u{a0}", with: " ") }

  /// Remplace « %@ » dans l'ordre, ou « %2$@ » par sa place, quand la langue range les mots autrement.
  static func fill(_ template: String, _ values: [String]) -> String {
    let values = Tongue.current.isRightToLeft ? values.map(\.isolated) : values
    var (text, next, rest) = ("", 0, Substring(template))
    while let sign = rest.firstIndex(of: "%") {
      text += rest[..<sign]
      let after = rest[rest.index(after: sign)...]
      let digits = after.prefix(while: \.isNumber)
      if after.hasPrefix("@") {
        text += next < values.count ? values[next] : ""
        next += 1
        rest = after.dropFirst()
      } else if let place = Int(digits), after.dropFirst(digits.count).hasPrefix("$@") {
        text += values.indices.contains(place - 1) ? values[place - 1] : ""
        rest = after.dropFirst(digits.count + 2)
      } else {
        text += "%"
        rest = after
      }
    }
    return text + rest
  }
}

extension String {
  /// Un nom, un chemin ou une durée au milieu d'une phrase arabe : sans ces deux marques invisibles, ses morceaux et la
  /// ponctuation autour changeraient de place. Un nombre seul s'en passe.
  var isolated: String { contains { !$0.isNumber && !".,".contains($0) } ? "\u{2068}\(self)\u{2069}" : self }

  /// Sans ces marques : ce que l'on envoie à un agent n'en porte aucune, un chemin doit s'y lire tel quel.
  public var bare: String { String(String.UnicodeScalarView(unicodeScalars.filter { $0 != "\u{2068}" && $0 != "\u{2069}" })) }

  /// Le sens de lecture, d'après la première lettre. `nil` sans aucune lettre.
  public var readsRightToLeft: Bool? {
    unicodeScalars.first(where: \.properties.isAlphabetic).map { (0x0590...0x08FF).contains($0.value) || (0xFB1D...0xFEFC).contains($0.value) }
  }
}

/// La phrase dans la langue affichée. Sans traduction, elle reste en français : `scripts/phrases.mjs` refuse ce cas.
/// `sense` sépare deux emplois d'un même mot français qu'une autre langue distingue : « Terminer » une session, ou une étape.
public func tr(_ phrase: Phrase, sense: StaticString? = nil) -> String {
  let key = sense.map { "\(phrase.key) [\($0)]" } ?? phrase.key
  return Phrase.fill(Tongue.current.table.phrases[key] ?? phrase.template, phrase.values)
}

/// Une phrase accordée avec un nombre. `many` porte toutes les valeurs ; une autre langue peut avoir plus de deux formes.
public func tr(_ count: Int, one: Phrase, many: Phrase) -> String {
  let tongue = Tongue.current
  let form = tongue.form(count)
  if let forms = tongue.table.plurals["\(one.key)|\(many.key)"], let template = forms[form] ?? forms["other"] {
    return Phrase.fill(template, many.values)
  }
  let phrase = count.magnitude < 2 ? one : many
  return Phrase.fill(phrase.template, phrase.values)
}
