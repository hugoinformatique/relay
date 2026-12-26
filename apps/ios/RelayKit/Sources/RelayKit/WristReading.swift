#if !os(watchOS)
import Foundation

extension WristState {
  /// Six sessions suffisent à un poignet, et tiennent dans un envoi de WatchConnectivity.
  public static let shown = 6

  /// L'état à montrer, lu sur le serveur par l'iPhone.
  public static func read(_ api: RelayAPI, server: String, guarded: Bool) async throws -> WristState {
    async let listed = api.sessions()
    async let pulse = api.live()
    let (all, live) = try await (listed, pulse)
    let lines = Dictionary(live.lines.map { ($0.session, $0) }, uniquingKeysWith: { first, _ in first })
    let ranked = all.filter { $0.kind.talks && $0.state == .running }
      .map { session in
        let line = lines[session.id]
        let mood = line?.mood ?? (session.waiting ? .asking : session.working == true ? .working : session.limited ? .limited : nil)
        let since = line?.sinceMs ?? session.lastActivityMs ?? session.createdAtMs
        return (session: session, line: line, mood: mood, since: since)
      }
      .sorted { one, two in
        func rank(_ mood: LiveMood?) -> Int { mood == .asking ? 0 : mood == .done ? 1 : 2 }
        // La demande que le serveur met en avant passe devant les autres : elle seule se règle d'ici.
        let (first, second) = (rank(one.mood), rank(two.mood))
        if first != second { return first < second }
        if (one.session.id == live.ask?.session) != (two.session.id == live.ask?.session) { return one.session.id == live.ask?.session }
        return one.since > two.since
      }
      .prefix(shown)

    let chats = await withTaskGroup(of: (String, Chat?).self) { group in
      for row in ranked { group.addTask { (row.session.id, try? await api.chat(row.session.id)) } }
      return await group.reduce(into: [String: Chat]()) { $0[$1.0] = $1.1 }
    }

    let sessions = ranked.map { row in
      let chat = chats[row.session.id]
      let reply = chat.flatMap(lastReply) ?? ""
      var ask: WristAsk?
      if let front = live.ask, front.session == row.session.id {
        ask = WristAsk(front, guarded: guarded)
      } else if row.session.waiting, let request = chat?.requests.first {
        let content = request.content.brief
        ask = WristAsk(request: request.id, title: content.title, subject: content.subject, onPhone: true)
      }
      return WristSession(
        id: row.session.id, name: row.session.name, folder: row.line?.folder ?? row.session.place, mood: row.mood,
        excerpt: cut(reply, 140), reply: cut(reply, 1500), ask: ask)
    }
    return WristState(server: server, sessions: sessions)
  }

  private static func lastReply(_ chat: Chat) -> String? {
    for item in chat.items.reversed() {
      if case .assistant(let body) = item.content { return plain(body.text) }
    }
    return nil
  }

  /// La montre affiche du texte nu : les marques de Markdown y seraient du bruit.
  static func plain(_ markdown: String) -> String {
    markdown.split(separator: "\n", omittingEmptySubsequences: false)
      .filter { !$0.hasPrefix("```") }
      .map { line in
        var text = String(line.drop { $0 == "#" }).replacingOccurrences(of: "**", with: "").replacingOccurrences(of: "`", with: "")
        if line.hasPrefix("#") { text = text.trimmingCharacters(in: .whitespaces) }
        return text
      }
      .joined(separator: "\n")
      .trimmingCharacters(in: .whitespacesAndNewlines)
  }

  static func cut(_ text: String, _ limit: Int) -> String {
    text.count <= limit ? text : text.prefix(limit - 1).trimmingCharacters(in: .whitespacesAndNewlines) + "…"
  }
}
#endif
