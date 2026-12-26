#if !os(watchOS)
import Foundation

/// Les tâches programmées, les demandes enregistrées, le retour en arrière, la recherche, le résumé du jour
/// et les tickets de la démonstration.
extension DemoServer {
  /// `nil` : la demande est pour le reste de la démonstration.
  func features(_ request: WireRequest, _ path: [String]) throws -> Data? {
    func body<T: Decodable>(_ type: T.Type) throws -> T { try RelayAPI.decode(type, from: request.body ?? Data()) }
    switch (request.method, path.first ?? "", path.count) {
    case ("GET", "routines", 1): return try answer(tasks())
    case ("POST", "routines", 1):
      var list = try tasks()
      count += 1
      let made = try routine("demo-tache-\(count)", body(RoutineSettings.self), created: now, runs: [])
      list.append(made)
      routines = list
      announce(.routines)
      return try answer(made)
    case ("PUT", "routines", 2):
      var list = try tasks()
      guard let index = list.firstIndex(where: { $0.id == path[1] }) else { throw Failure("routine_not_found") }
      list[index] = try routine(path[1], body(RoutineSettings.self), created: list[index].createdAtMs, runs: list[index].runs)
      routines = list
      announce(.routines)
      return try answer(list[index])
    case ("DELETE", "routines", 2):
      routines = try tasks().filter { $0.id != path[1] }
      announce(.routines)
      return Data()
    case ("POST", "routines", 3):
      var list = try tasks()
      guard let index = list.firstIndex(where: { $0.id == path[1] }) else { throw Failure("routine_not_found") }
      let task = list[index]
      let session = try open(CreateSession(copy: nil, cwd: task.cwd, kind: task.kind, name: task.name))
      count += 1
      list[index].runs.insert(RoutineRun(atMs: now, id: "demo-passage-\(count)", outcome: .running, sessionId: session.id), at: 0)
      routines = list
      announce(.routines)
      return try answer(list[index])

    case ("GET", "prompts", 1): return try answer(saved())
    case ("POST", "prompts", 1):
      var list = try saved()
      count += 1
      let settings = try body(PromptSettings.self)
      let made = SavedPrompt(name: settings.name, projectPath: settings.projectPath, text: settings.text, createdAtMs: now, id: "demo-demande-\(count)")
      list.append(made)
      prompts = list
      announce(.prompts)
      return try answer(made)
    case ("PUT", "prompts", 2):
      var list = try saved()
      guard let index = list.firstIndex(where: { $0.id == path[1] }) else { throw Failure("prompt_not_found") }
      let settings = try body(PromptSettings.self)
      list[index] = SavedPrompt(name: settings.name, projectPath: settings.projectPath, text: settings.text, createdAtMs: list[index].createdAtMs, id: path[1])
      prompts = list
      announce(.prompts)
      return try answer(list[index])
    case ("DELETE", "prompts", 2):
      prompts = try saved().filter { $0.id != path[1] }
      announce(.prompts)
      return Data()

    // La démonstration ne garde d'état que pour la session des factures, celle qui a de vrais changements.
    case ("GET", "sessions", 3) where path[2] == "points":
      return try answer(Points(access: .ready, items: kept(path[1])))
    case ("GET", "sessions", 4) where path[2] == "points":
      guard let point = try kept(path[1]).first(where: { $0.id == path[3] }) else { throw Failure("point_not_found") }
      var detail = try load("point", PointDetail.self)
      (detail.id, detail.kind, detail.atMs, detail.text) = (point.id, point.kind, point.atMs, point.text)
      return try answer(detail)
    case ("POST", "sessions", 5) where path[2] == "points":
      var list = try kept(path[1])
      guard list.contains(where: { $0.id == path[3] }) else { throw Failure("point_not_found") }
      count += 1
      let undo = RestorePoint(atMs: now, id: "demo-retour-\(count)", kind: .restore)
      list.insert(undo, at: 0)
      points[path[1]] = list
      return try answer(Restored(files: try load("point", PointDetail.self).filesTotal, undo: undo))

    case ("GET", "search", 1): return try answer(found(request.query["q"] ?? ""))
    case ("POST", "conversations", 2):
      let wanted = try body(OpenConversation.self)
      let past = try load("digest", DayDigest.self).projects.flatMap { project in project.conversations.map { (project, $0) } }
        .first { $0.1.conversationId == wanted.conversationId }
      guard let (project, old) = past else { throw Failure("conversation_not_found") }
      let session = try open(CreateSession(copy: nil, cwd: project.path, kind: wanted.kind, name: old.name))
      chats[session.id]?.items = [(old.asked, true), (old.answered, false)].enumerated().compactMap { index, said in
        said.0.map { text in
          ChatItem(atMs: now, content: said.1 ? .user(.init(images: 0, text: text)) : .assistant(.init(streaming: false, text: text)), id: "demo-repris-\(index)", order: index + 1)
        }
      }
      return try answer(session)

    case ("GET", "digest", 1):
      let day = request.query["day"] ?? ""
      guard day == DayReport.day(.now) else { return try answer(DayDigest(accounts: [], day: day, elsewhere: [], projects: [], routines: [])) }
      var digest = try load("digest", DayDigest.self)
      digest.day = day
      return try answer(digest)

    case ("GET", "issues", 1):
      var issues = try load("issues", Issues.self)
      for index in issues.repositories.indices {
        for at in issues.repositories[index].issues.indices { issues.repositories[index].issues[at].sessionId = taken[issues.repositories[index].issues[at].number] }
      }
      return try answer(issues)
    case ("GET", "projects", 4) where path[2] == "issues":
      var issue = try load("issue-\(path[3])", IssueDetail.self)
      issue.sessionId = taken[issue.number]
      return try answer(issue)
    case ("POST", "projects", 5) where path[2] == "issues":
      let wanted = try body(StartIssue.self)
      let issue = try load("issue-\(path[3])", IssueDetail.self)
      let session = try open(CreateSession(accountId: wanted.accountId, copy: NewCopy(name: "ticket-\(issue.number)"), cwd: "/home/demo/projets/atelier-velo", kind: wanted.kind))
      taken[issue.number] = session.id
      return try answer(session)
    default: return nil
    }
  }

  private func tasks() throws -> [Routine] {
    if let routines { return routines }
    // L'heure du prochain passage se calcule d'ici : enregistrée, elle vieillirait avec la démonstration.
    return try load("routines", [Routine].self).map { task in
      var task = task
      task.nextAtMs = task.enabled ? Planning.next(task.rhythm) : nil
      return task
    }
  }

  private func saved() throws -> [SavedPrompt] {
    if let prompts { return prompts }
    return try load("prompts", [SavedPrompt].self)
  }

  private func kept(_ session: String) throws -> [RestorePoint] {
    if let list = points[session] { return list }
    return session == "demo-4" ? try load("points", Points.self).items : []
  }

  private func routine(_ id: String, _ settings: RoutineSettings, created: Int, runs: [RoutineRun]) throws -> Routine {
    let next = settings.enabled ? Planning.next(settings.rhythm) : nil
    return Routine(
      accountId: settings.accountId, copy: settings.copy, cwd: settings.cwd, enabled: settings.enabled, kind: settings.kind,
      name: settings.name, rhythm: settings.rhythm, text: settings.text, timezone: settings.timezone,
      createdAtMs: created, id: id, nextAtMs: next, runs: runs)
  }

  /// Comme l'agent : majuscules et accents ne comptent pas, tous les mots doivent être présents.
  private func found(_ query: String) throws -> SearchResults {
    let words = query.split(separator: " ").map(String.init)
    guard words.joined().count >= 2 else { throw Failure("query_too_short") }
    let options: String.CompareOptions = [.caseInsensitive, .diacriticInsensitive]
    func hits(_ said: [(Speaker, Int?, String)]) -> [SearchHit] {
      let all = said.map(\.2).joined(separator: " ")
      guard words.allSatisfy({ all.range(of: $0, options: options) != nil }) else { return [] }
      return said.reversed().compactMap { speaker, at, text in
        guard let match = words.lazy.compactMap({ text.range(of: $0, options: options) }).first else { return nil }
        let rest = text[match.upperBound...]
        // Coupé entre deux mots, et cela se voit.
        let kept = rest.count > 80 ? "\(rest.prefix(80).split(separator: " ", omittingEmptySubsequences: false).dropLast().joined(separator: " "))…" : String(rest)
        return SearchHit(after: kept, atMs: at, before: String(text[..<match.lowerBound].suffix(80)), matched: String(text[match]), speaker: speaker)
      }
    }
    var results: [FoundConversation] = []
    for session in sessions where session.kind.talks {
      let said: [(Speaker, Int?, String)] = (chats[session.id]?.items ?? []).compactMap { item in
        switch item.content {
        case .user(let body): (.user, item.atMs, body.text)
        case .assistant(let body): (.assistant, item.atMs, body.text)
        default: nil
        }
      }
      let matching = hits(said)
      if matching.isEmpty { continue }
      results.append(FoundConversation(
        accountId: session.accountId, conversationId: session.conversationId ?? session.id, folder: session.cwd, hits: Array(matching.prefix(3)),
        hitsTotal: matching.count, kind: session.kind, lastAtMs: session.lastActivityMs, name: session.name, projectPath: session.projectPath ?? session.cwd, sessionId: session.id))
    }
    // Les conversations terminées de la journée se retrouvent aussi.
    for project in try load("digest", DayDigest.self).projects {
      for old in project.conversations where old.sessionId == nil {
        let matching = hits([(.user, old.lastAtMs, old.asked ?? ""), (.assistant, old.lastAtMs, old.answered ?? "")])
        if matching.isEmpty { continue }
        results.append(FoundConversation(
          accountId: old.accountId, conversationId: old.conversationId, folder: project.path, hits: matching, hitsTotal: matching.count,
          kind: old.kind, lastAtMs: old.lastAtMs, name: old.name, projectPath: project.path))
      }
    }
    return SearchResults(conversations: results.sorted { ($0.lastAtMs ?? 0) > ($1.lastAtMs ?? 0) }, partial: false)
  }
}
#endif
