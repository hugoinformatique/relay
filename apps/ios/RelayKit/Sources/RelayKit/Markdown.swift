import Foundation

/// Le Markdown que les agents écrivent, découpé en blocs. Le texte en ligne garde ses marques : l'app le
/// met en forme avec `AttributedString`. Un bloc encore en cours d'écriture se lit sans attendre sa fin.
public enum MarkdownBlock: Hashable, Sendable {
  case heading(Int, String)
  case paragraph(String)
  case list([MarkdownItem])
  case code(language: String?, text: String)
  case quote([MarkdownBlock])
  case table(header: [String], rows: [[String]])
  case rule

  public static func parse(_ text: String) -> [MarkdownBlock] {
    var parser = Parser(lines: text.replacingOccurrences(of: "\r\n", with: "\n").components(separatedBy: "\n"))
    return parser.blocks()
  }
}

public struct MarkdownItem: Hashable, Sendable {
  public enum Mark: Hashable, Sendable {
    case bullet, number(Int), task(Bool)
    var isNumber: Bool { if case .number = self { true } else { false } }
  }
  public var depth: Int
  public var mark: Mark
  public var text: String
}

private struct Parser {
  let lines: [String]
  var at = 0

  init(lines: [String]) { self.lines = lines }

  mutating func blocks() -> [MarkdownBlock] {
    var blocks: [MarkdownBlock] = []
    var paragraph: [String] = []
    func close() {
      if !paragraph.isEmpty { blocks.append(.paragraph(paragraph.joined(separator: "\n"))) }
      paragraph = []
    }
    while at < lines.count {
      let line = lines[at]
      let trimmed = line.trimmingCharacters(in: .whitespaces)
      if trimmed.isEmpty {
        close()
        at += 1
      } else if let fence = Self.fence(trimmed) {
        close()
        blocks.append(code(fence, indent: line.prefix { $0 == " " }.count))
      } else if let (level, title) = Self.heading(trimmed) {
        close()
        blocks.append(.heading(level, title))
        at += 1
      } else if Self.isRule(trimmed) {
        close()
        blocks.append(.rule)
        at += 1
      } else if trimmed.hasPrefix(">") {
        close()
        var inner: [String] = []
        while at < lines.count {
          let line = lines[at].trimmingCharacters(in: .whitespaces)
          guard line.hasPrefix(">") else { break }
          inner.append(String(line.dropFirst().drop { $0 == " " }))
          at += 1
        }
        var parser = Parser(lines: inner)
        blocks.append(.quote(parser.blocks()))
      } else if at + 1 < lines.count, trimmed.contains("|"), Self.isDivider(lines[at + 1]) {
        close()
        blocks.append(table())
      } else if Self.item(line) != nil {
        close()
        blocks.append(list())
      } else {
        paragraph.append(trimmed)
        at += 1
      }
    }
    close()
    return blocks
  }

  static func fence(_ line: String) -> (mark: Character, count: Int, language: String?)? {
    guard let mark = line.first, mark == "`" || mark == "~" else { return nil }
    let count = line.prefix { $0 == mark }.count
    let info = line.dropFirst(count).trimmingCharacters(in: .whitespaces)
    guard count >= 3, !info.contains("`") else { return nil }
    return (mark, count, info.split(separator: " ").first.map(String.init))
  }

  mutating func code(_ fence: (mark: Character, count: Int, language: String?), indent: Int) -> MarkdownBlock {
    var body: [String] = []
    at += 1
    while at < lines.count {
      let line = lines[at]
      at += 1
      let trimmed = line.trimmingCharacters(in: .whitespaces)
      if trimmed.count >= fence.count, trimmed.allSatisfy({ $0 == fence.mark }) { break }
      let spaces = min(indent, line.prefix { $0 == " " }.count)
      body.append(String(line.dropFirst(spaces)))
    }
    return .code(language: fence.language, text: body.joined(separator: "\n"))
  }

  static func heading(_ line: String) -> (Int, String)? {
    let level = line.prefix { $0 == "#" }.count
    guard (1...6).contains(level), line.dropFirst(level).first == " " else { return nil }
    var title = line.dropFirst(level).trimmingCharacters(in: .whitespaces)
    while title.hasSuffix("#") { title.removeLast() }
    return (level, title.trimmingCharacters(in: .whitespaces))
  }

  static func isRule(_ line: String) -> Bool {
    let marks = line.filter { $0 != " " }
    guard marks.count >= 3, let first = marks.first, "-*_".contains(first) else { return false }
    return marks.allSatisfy { $0 == first }
  }

  static func isDivider(_ line: String) -> Bool {
    let line = line.trimmingCharacters(in: .whitespaces)
    return line.contains("-") && line.contains("|") && line.allSatisfy { "|-: ".contains($0) }
  }

  static func cells(_ line: String) -> [String] {
    var line = Substring(line.trimmingCharacters(in: .whitespaces))
    if line.hasPrefix("|") { line = line.dropFirst() }
    if line.hasSuffix("|"), !line.hasSuffix("\\|") { line = line.dropLast() }
    var (cells, cell, escaped, code): ([String], String, Bool, Bool) = ([], "", false, false)
    for character in line {
      if escaped {
        if character != "|" { cell.append("\\") }
        cell.append(character)
        escaped = false
      } else if character == "\\" {
        escaped = true
      } else if character == "|", !code {
        cells.append(cell.trimmingCharacters(in: .whitespaces))
        cell = ""
      } else {
        if character == "`" { code.toggle() }
        cell.append(character)
      }
    }
    if escaped { cell.append("\\") }
    return cells + [cell.trimmingCharacters(in: .whitespaces)]
  }

  mutating func table() -> MarkdownBlock {
    let header = Self.cells(lines[at])
    at += 2
    var rows: [[String]] = []
    while at < lines.count, lines[at].contains("|") {
      let row = Self.cells(lines[at])
      rows.append((0..<header.count).map { $0 < row.count ? row[$0] : "" })
      at += 1
    }
    return .table(header: header, rows: rows)
  }

  static func item(_ line: String) -> (indent: Int, mark: MarkdownItem.Mark, text: String)? {
    let indent = line.prefix { $0 == " " || $0 == "\t" }.reduce(0) { $0 + ($1 == "\t" ? 4 : 1) }
    let rest = line.drop { $0 == " " || $0 == "\t" }
    if let first = rest.first, "-*+".contains(first), rest.dropFirst().first == " " {
      let text = rest.dropFirst(2).trimmingCharacters(in: .whitespaces)
      for (box, done) in [("[ ] ", false), ("[x] ", true), ("[X] ", true)] where text.hasPrefix(box) {
        return (indent, .task(done), String(text.dropFirst(4)))
      }
      return (indent, .bullet, text)
    }
    let digits = rest.prefix { $0.isASCII && $0.isNumber }
    let after = rest.dropFirst(digits.count)
    if (1...9).contains(digits.count), let mark = after.first, mark == "." || mark == ")", after.dropFirst().first == " " {
      return (indent, .number(Int(digits) ?? 1), after.dropFirst(2).trimmingCharacters(in: .whitespaces))
    }
    return nil
  }

  mutating func list() -> MarkdownBlock {
    var items: [MarkdownItem] = []
    var levels: [Int] = []
    while at < lines.count {
      let line = lines[at]
      let trimmed = line.trimmingCharacters(in: .whitespaces)
      if let (indent, mark, text) = Self.item(line), !Self.isRule(trimmed) {
        while let last = levels.last, indent < last { levels.removeLast() }
        // Des numéros juste après des puces ouvrent une autre liste.
        if levels.count == 1, let first = items.first, first.mark.isNumber != mark.isNumber, indent <= levels[0] + 1 { break }
        if levels.last.map({ indent > $0 + 1 }) ?? true { levels.append(indent) }
        items.append(MarkdownItem(depth: levels.count - 1, mark: mark, text: text))
        at += 1
      } else if trimmed.isEmpty {
        // Une liste aérée continue si l'élément suivant arrive juste après.
        guard at + 1 < lines.count, Self.item(lines[at + 1]) != nil else { break }
        at += 1
      } else if line.hasPrefix("  "), Self.fence(trimmed) == nil {
        items[items.count - 1].text += "\n" + trimmed
        at += 1
      } else {
        break
      }
    }
    return .list(items)
  }
}

extension MarkdownBlock {
  /// Une image n'est pas chargée : elle vient d'ailleurs. Un lien l'ouvre dans le navigateur, et le code reste tel quel.
  /// GitHub nomme « image » celles qui n'ont pas de nom.
  public static func linkingImages(_ text: String) -> String {
    text.replacing(/(`+[^`]*`+)|!\[([^\]]*)\]\((https?:\/\/[^\s)]+)(?:\s+"[^"]*")?\)/) { match -> String in
      if let code = match.output.1 { return String(code) }
      let name = (match.output.2 ?? "").trimmingCharacters(in: .whitespaces)
      return "[\(name.isEmpty || name.lowercased() == "image" ? "Image" : "Image : \(name)")](\(match.output.3 ?? ""))"
    }
  }
}
