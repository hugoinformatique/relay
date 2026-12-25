import Foundation

extension Chat {
  /// Fusionne une réponse avec ce qui est déjà connu. L'agent n'envoie que ce qui a changé.
  public func merged(with next: Chat) -> Chat {
    guard !next.full, epoch == next.epoch else { return next }
    var result = next
    result.hasEarlier = hasEarlier
    guard !next.items.isEmpty || !next.removed.isEmpty else {
      result.items = items
      return result
    }
    let gone = Set(next.removed)
    let fresh = Dictionary(next.items.map { ($0.id, $0) }, uniquingKeysWith: { $1 })
    let known = Set(items.map(\.id))
    result.items = items.compactMap { gone.contains($0.id) ? nil : fresh[$0.id] ?? $0 }
    result.items += next.items.filter { !known.contains($0.id) }
    result.items.sort { $0.order < $1.order }
    return result
  }

  /// Ajoute une page plus ancienne en tête.
  public func preceded(by past: Chat) -> Chat {
    guard past.epoch == epoch else { return self }
    let known = Set(items.map(\.id))
    var result = self
    result.hasEarlier = past.hasEarlier
    result.items = past.items.filter { !known.contains($0.id) } + items
    return result
  }

  public var lastUserOrder: Int {
    items.last { if case .user = $0.content { true } else { false } }?.order ?? -1
  }
}

/// Un passage de la conversation. Les gestes qui se suivent forment un seul bloc de travail.
public enum Passage: Identifiable, Hashable, Sendable {
  case item(ChatItem)
  case work([ChatItem])

  public var id: String {
    switch self {
    case .item(let item): item.id
    case .work(let steps): "work-\(steps[0].id)"
    }
  }

  public static func group(_ items: [ChatItem]) -> [Passage] {
    var passages: [Passage] = []
    var steps: [ChatItem] = []
    func flush() {
      if !steps.isEmpty { passages.append(.work(steps)) }
      steps = []
    }
    for item in items {
      switch item.content {
      case .tool, .reasoning: steps.append(item)
      case .unknown: continue
      default:
        flush()
        passages.append(.item(item))
      }
    }
    flush()
    return passages
  }
}

/// Résumé d'un bloc de travail.
public struct WorkSummary: Hashable, Sendable {
  public struct File: Hashable, Sendable, Identifiable {
    public var path: String
    public var added: Int
    public var removed: Int
    public var id: String { path }
  }

  public var steps: Int
  public var failed: Int
  public var files: [File]
  /// Dernier geste, encore en cours.
  public var running: ChatTool?
  public var tasks: [ChatTask]
  /// Du premier au dernier geste, quand les dates sont connues.
  public var spentMs: Int?

  public init(_ items: [ChatItem]) {
    let tools = items.compactMap { item -> ChatTool? in if case .tool(let tool) = item.content { tool } else { nil } }
    steps = items.count
    failed = tools.count { $0.state == .failed }
    running = tools.last { $0.state == .running }
    tasks = tools.last { !$0.tasks.isEmpty }?.tasks ?? []
    var files: [File] = []
    for tool in tools where tool.state == .done {
      for change in tool.files {
        if let index = files.firstIndex(where: { $0.path == change.path }) {
          files[index].added += change.added
          files[index].removed += change.removed
        } else {
          files.append(File(path: change.path, added: change.added, removed: change.removed))
        }
      }
    }
    self.files = files
    if let first = items.first?.atMs, let last = items.last, let end = last.atMs {
      var tail = 0
      if case .tool(let tool) = last.content { tail = tool.durationMs ?? 0 }
      spentMs = max(0, end + tail - first)
    }
  }
}

/// Une ligne d'un diff unifié.
public struct DiffLine: Hashable, Sendable, Identifiable {
  public enum Kind: Sendable { case added, removed, same, hunk }
  public var id: Int
  public var kind: Kind
  public var old: Int?
  public var new: Int?
  public var text: String

  public static func parse(_ patch: String, limit: Int = 2000) -> [DiffLine] {
    var (lines, old, new): ([DiffLine], Int, Int) = ([], 0, 0)
    for line in patch.split(separator: "\n", omittingEmptySubsequences: false).prefix(limit) {
      let index = lines.count
      if line.hasPrefix("@@") {
        let numbers = line.split(separator: " ").filter { $0.hasPrefix("-") || $0.hasPrefix("+") }
          .compactMap { $0.dropFirst().split(separator: ",").first.flatMap { Int($0) } }
        if numbers.count >= 2 { (old, new) = (numbers[0], numbers[1]) }
        lines.append(DiffLine(id: index, kind: .hunk, text: String(line)))
      } else if line.hasPrefix("+++") || line.hasPrefix("---") && index == 0 || line.hasPrefix("\\") {
        continue
      } else if line.hasPrefix("+") {
        lines.append(DiffLine(id: index, kind: .added, new: new, text: String(line.dropFirst())))
        new += 1
      } else if line.hasPrefix("-") {
        lines.append(DiffLine(id: index, kind: .removed, old: old, text: String(line.dropFirst())))
        old += 1
      } else if !(line.isEmpty && lines.isEmpty) {
        lines.append(DiffLine(id: index, kind: .same, old: old, new: new, text: String(line.dropFirst())))
        old += 1
        new += 1
      }
    }
    if let last = lines.last, last.kind == .same, last.text.isEmpty { lines.removeLast() }
    return lines
  }
}
