import Foundation
import Testing
@testable import RelayKit

@Suite struct PushProfileTests {
  /// Un vrai profil est un plist entouré d'octets de signature qui ne sont pas du texte.
  func profile(_ rights: String) -> Data { Data([0x30, 0x82, 0xFF, 0xFE]) + Data("<key>Entitlements</key><dict>\(rights)</dict>".utf8) + Data([0xA0, 0x80]) }

  @Test func followsTheSignature() {
    #expect(PushEnvironment.allowed(byProfile: nil) == .production)
    #expect(PushEnvironment.allowed(byProfile: profile("<key>aps-environment</key>\n\t\t<string>development</string>")) == .sandbox)
    #expect(PushEnvironment.allowed(byProfile: profile("<key>aps-environment</key><string>production</string>")) == .production)
  }

  @Test func aFreeAccountHasNoPush() {
    #expect(PushEnvironment.allowed(byProfile: profile("<key>application-identifier</key><string>ABCDE12345.exemple</string>")) == nil)
  }
}

@Suite struct PairingTests {
  let print = String(repeating: "ab", count: 32)
  func link(_ host: String = "100.64.0.9", _ more: String = "") -> String {
    "relay://pair?v=1&host=\(host)&port=7410&fp=\(print)&code=0A1B2C3D4E&name=mon%20serveur\(more)"
  }

  @Test func readsTheCodeShownByTheMac() throws {
    let link = try PairingLink(link())
    #expect(link == PairingLink(host: "100.64.0.9", port: 7410, fingerprint: print, code: "0A1B2C3D4E", name: "mon serveur"))
  }

  @Test(arguments: ["https://example.com", "relay://other?v=1", "", "WIFI:S:maison;;"])
  func ignoresOtherCodes(text: String) { #expect(throws: PairingLink.Refusal.notRelay) { try PairingLink(text) } }

  @Test(arguments: ["exemple.com", "1.2.3", "1.2.3.400", "::1", "1.2.3.4@evil.com", "١.2.3.4"])
  func refusesAnythingButAnAddress(host: String) { #expect(throws: PairingLink.Refusal.self) { try PairingLink(link(host)) } }

  @Test func saysWhenTheMacIsNewer() {
    #expect(throws: PairingLink.Refusal.newer) { try PairingLink(link().replacingOccurrences(of: "v=1", with: "v=2")) }
  }
}

@Suite struct ConversationTests {
  func item(_ id: String, _ order: Int, _ text: String = "") -> ChatItem {
    ChatItem(content: .assistant(.init(streaming: false, text: text)), id: id, order: order)
  }
  func chat(_ items: [ChatItem], removed: [String] = [], full: Bool = false, epoch: String = "e", earlier: Bool = false) -> Chat {
    Chat(agents: [], busy: false, epoch: epoch, full: full, hasEarlier: earlier, items: items, removed: removed, requests: [], revision: 2, state: .ready)
  }

  @Test func onlyTouchesWhatChanged() {
    let known = chat([item("a", 1), item("b", 2), item("c", 3)], earlier: true)
    let merged = known.merged(with: chat([item("b", 2, "neuf"), item("d", 4)], removed: ["a"]))
    #expect(merged.items.map(\.id) == ["b", "c", "d"])
    #expect(merged.items[0] == item("b", 2, "neuf"))
    #expect(merged.hasEarlier)
  }

  @Test func startsOverWhenTheAgentDoes() {
    let known = chat([item("a", 1)])
    #expect(known.merged(with: chat([item("z", 1)], epoch: "autre")).items.map(\.id) == ["z"])
    #expect(known.merged(with: chat([], full: true)).items.isEmpty)
  }

  @Test func addsThePastOnce() {
    let known = chat([item("b", 2)], earlier: true)
    let whole = known.preceded(by: chat([item("a", 1), item("b", 2)]))
    #expect(whole.items.map(\.id) == ["a", "b"])
    #expect(!whole.hasEarlier)
  }

  @Test func groupsTheWork() throws {
    let chat: Chat = try Fixtures.load("chat-demo-1")
    let passages = Passage.group(chat.items)
    let blocks = passages.compactMap { if case .work(let steps) = $0 { steps } else { nil } }
    #expect(blocks.map(\.count) == [4, 2, 1])
    let first = WorkSummary(blocks[0])
    #expect(first.files == [.init(path: "src/horaires.ts", added: 2, removed: 1)])
    #expect(first.failed == 0 && first.running == nil)
    #expect(WorkSummary(blocks[2]).running?.action == .edit)
  }

  @Test func readsAPatch() {
    let lines = DiffLine.parse("@@ -1,2 +1,3 @@\n un\n-deux\n+2\n+trois\n")
    #expect(lines.map(\.kind) == [.hunk, .same, .removed, .added, .added])
    #expect(lines.map(\.new) == [nil, 1, nil, 2, 3])
    #expect(lines[2].old == 2 && lines[2].text == "deux")
  }
}

@Suite struct MarkdownTests {
  @Test func readsWhatAgentsWrite() {
    let blocks = MarkdownBlock.parse("""
      ## Créneaux

      Les **12 tests** passent.
      Suite.

      - un
        - deux
      - [x] trois

      1. a
      2. b

      > note

      | Jour | Heure |
      |---|---|
      | samedi | `9h|12h` |

      ```ts
      const a = 1;
        b
      ```
      ---
      """)
    #expect(blocks == [
      .heading(2, "Créneaux"), .paragraph("Les **12 tests** passent.\nSuite."),
      .list([.init(depth: 0, mark: .bullet, text: "un"), .init(depth: 1, mark: .bullet, text: "deux"), .init(depth: 0, mark: .task(true), text: "trois")]),
      .list([.init(depth: 0, mark: .number(1), text: "a"), .init(depth: 0, mark: .number(2), text: "b")]),
      .quote([.paragraph("note")]), .table(header: ["Jour", "Heure"], rows: [["samedi", "`9h|12h`"]]),
      .code(language: "ts", text: "const a = 1;\n  b"), .rule,
    ])
  }

  @Test func readsACodeBlockStillBeingWritten() {
    #expect(MarkdownBlock.parse("Voici :\n```sh\nnpm te") == [.paragraph("Voici :"), .code(language: "sh", text: "npm te")])
  }

  @Test(arguments: ["", "|", "|-|", "- ", "#", "```", ">", "> >\n>", "1.", "| a |\n|---|", "****", "\t- a\n\t\t- b", "a\n|-"])
  func neverStops(text: String) { _ = MarkdownBlock.parse(text) }

  @Test("une image devient un lien, qu'elle ait un nom ou non")
  func imagesOpen() {
    #expect(MarkdownBlock.linkingImages("voir ![](https://exemple.fr/a.png)") == "voir [Image](https://exemple.fr/a.png)")
    #expect(MarkdownBlock.linkingImages("![image](https://exemple.fr/a.png)") == "[Image](https://exemple.fr/a.png)")
    #expect(MarkdownBlock.linkingImages("![Le panier](https://exemple.fr/a.png \"vue\")") == "[Image : Le panier](https://exemple.fr/a.png)")
    #expect(MarkdownBlock.linkingImages("`![a](https://exemple.fr/a.png)`") == "`![a](https://exemple.fr/a.png)`")
    #expect(MarkdownBlock.linkingImages("[ici](https://exemple.fr)") == "[ici](https://exemple.fr)")
  }

  @Test("une capture collée sur GitHub reste, comme une image")
  func pastedPictures() {
    #expect(readable("Avant\n<img width=\"300\" alt=\"Le [panier]\" src=\"https://exemple.fr/a.png\" />\n") == "Avant\n![Le panier](https://exemple.fr/a.png)")
    #expect(readable("<img src='https://exemple.fr/a.png'>") == "![](https://exemple.fr/a.png)")
    #expect(readable("`<img src=\"a.png\">`") == "`<img src=\"a.png\">`")
    #expect(readable("<img alt=\"sans adresse\">") == "")
  }
}

@Suite struct FrameTests {
  @Test func matchesTheAgent() throws {
    let data = Data([1, 0, 0, 0, 0, 0, 0, 1, 2, 104, 105])
    let frame = try #require(TerminalFrame(data))
    #expect(frame.kind == .output && frame.position == 258 && frame.bytes == Data("hi".utf8))
    #expect(frame.next == 260 && frame.encoded == data)
    #expect(TerminalFrame(Data([2, 0, 0, 0, 0, 0, 0, 0, 9]))?.next == 9)
    #expect(TerminalFrame(Data([1, 0])) == nil && TerminalFrame(Data([7, 0, 0, 0, 0, 0, 0, 0, 0])) == nil)
    // Une tranche ne commence pas à l'indice zéro.
    #expect(TerminalFrame((Data([9]) + data).dropFirst())?.position == 258)
  }
}

@Suite struct FormatTests {
  let paris = TimeZone(identifier: "Europe/Paris")!
  let now = Date(timeIntervalSince1970: 1_798_156_068) // 25 décembre 2026, 00:47 à Paris
  func ms(_ hours: Double) -> Int { Format.ms(now.addingTimeInterval(hours * 3600)) }

  @Test func durations() {
    #expect(Format.lasting(ms: 8_200) == "8 s")
    #expect(Format.lasting(ms: 72_000) == "1 min 12")
    #expect(Format.lasting(ms: 7_500_000) == "2 h 05")
  }

  @Test func counts() {
    #expect([0, 940, 1200, 9960, 388_000, 999_600, 1_240_000, 36_283_000, 2_000_000_000].map(Format.count)
      == ["0", "940", "1,2\u{a0}k", "10\u{a0}k", "388\u{a0}k", "1\u{a0}M", "1,2\u{a0}M", "36\u{a0}M", "2\u{a0}Md"])
  }

  @Test func dates() {
    #expect(Format.ago(ms: ms(-0.2), now: now, zone: paris) == "12\u{a0}min")
    #expect(Format.ago(ms: ms(-0.5), now: now, zone: paris) == "30\u{a0}min")
    #expect(Format.ago(ms: ms(-2), now: now, zone: paris) == "hier")
    #expect(Format.when(ms: ms(2), now: now, zone: paris) == "à 02:47")
    #expect(Format.when(ms: ms(24), now: now, zone: paris) == "demain à 00:47")
    #expect(Format.when(ms: ms(72), now: now, zone: paris) == "lundi à 00:47")
    #expect(Format.moment(ms: ms(2), now: now, zone: paris) == "Aujourd’hui à 02:47")
    #expect(Format.moment(ms: ms(72), now: now, zone: paris) == "Lundi à 00:47")
  }

  @Test func lists() {
    #expect(Format.list(["Noa"]) == "Noa" && Format.list(["Noa", "Lina", "Sacha"]) == "Noa, Lina et Sacha")
  }

  @Test func pathsStayInOnePiece() {
    #expect(WireRequest("GET", "/v1/a/b%2Fc", query: ["epoch": "a+b&c", "since": "2"]).target == "/v1/a/b%2Fc?epoch=a%2Bb%26c&since=2")
    #expect(RelayAPI.segment("a/b c") == "a%2Fb%20c")
  }
}

@Suite struct AdvisorTests {
  let now = 1_800_000_000_000
  func candidate(_ id: String, five: Double?, week: Double?, fiveIn: Int = 200, weekIn: Int = 6000, main: Bool = false, refused: Bool = false, login: LoginState = .loggedIn) -> Advisor.Candidate {
    let limits = [(300, five, fiveIn), (10_080, week, weekIn)].compactMap { minutes, used, left in
      used.map { RateLimit(resetsAtMs: now + left * 60_000, usedPercent: $0, windowMinutes: minutes) }
    }
    let usage = AccountUsage(accountId: id, daily: [], rateLimits: RateLimits(limits: limits, observedAtMs: now, source: .statusline), tool: .claude)
    return .init(account: Account(configDir: "", default: main, id: id, label: id, login: login, tool: .claude), usage: usage, refused: refused)
  }

  @Test func prefersRoomThenTheDefault() {
    #expect(Advisor.advise([candidate("a", five: 60, week: 20), candidate("b", five: 10, week: 20)], nowMs: now)?.accountId == "b")
    #expect(Advisor.advise([candidate("a", five: 20, week: 20), candidate("b", five: 20.4, week: 20, main: true)], nowMs: now)?.accountId == "b")
  }

  @Test func usesWhatWouldBeLost() throws {
    let advice = try #require(Advisor.advise([candidate("a", five: 5, week: 5), candidate("b", five: 40, week: 20, weekIn: 300)], nowMs: now))
    #expect(advice.accountId == "b")
    guard case .expiring(let minutes, _, let rest) = advice.reason else { Issue.record("raison inattendue"); return }
    #expect(minutes == 10_080 && rest == 80)
  }

  @Test func aFullAccountComesLast() throws {
    let advice = try #require(Advisor.advise([candidate("a", five: 100, week: 5), candidate("b", five: 95, week: 20)], nowMs: now))
    #expect(advice.accountId == "b" && advice.only && advice.reason == .least(5))
    let blocked = try #require(Advisor.advise([candidate("a", five: 100, week: 5, fiveIn: 90), candidate("b", five: 100, week: 100)], nowMs: now))
    #expect(blocked.accountId == "a" && blocked.reason == .blocked(untilMs: now + 90 * 60_000))
  }

  @Test func staysSilentWithoutAChoice() {
    #expect(Advisor.advise([candidate("a", five: 10, week: 5)], nowMs: now) == nil)
    #expect(Advisor.advise([candidate("a", five: nil, week: nil), candidate("b", five: nil, week: nil)], nowMs: now) == nil)
    #expect(Advisor.advise([candidate("a", five: 10, week: 5), candidate("b", five: 1, week: 1, login: .loggedOut)], nowMs: now) == nil)
  }

  @Test func aRefusalCountsUntilARenewal() throws {
    let advice = try #require(Advisor.advise([candidate("a", five: 10, week: 5, refused: true), candidate("b", five: 80, week: 50)], nowMs: now))
    #expect(advice.accountId == "b" && advice.only)
  }
}

@Suite struct LiveTests {
  @Test func offersOnlyWhatCanBeRead() throws {
    let edit: Live = try Fixtures.load("live-autorisation")
    #expect(edit.ask?.quickReplies.map(\.label) == ["Autoriser", "Refuser"])
    #expect(edit.headline == "Une réponse est attendue" && edit.leading?.session == "demo-1")
    var ask = try #require(edit.ask)
    guard case .approval(var content) = ask.content else { Issue.record("mauvais cas"); return }
    content.partial = true
    ask.content = .approval(content)
    #expect(ask.quickReplies.isEmpty)
  }

  @Test func answersAQuestionWithItsOption() {
    let ask = LiveAsk(atMs: 0, content: .question(.init(id: "q0", options: ["9h", "10h"], partial: false, text: "Quand ?")), others: 0, request: "r", session: "s")
    #expect(ask.quickReplies.map(\.label) == ["9h", "10h"])
    #expect(ask.quickReplies[1].reply == .answers(.init(answers: ["q0": ["10h"]])))
  }

  @Test func neverAllowsWhatASmallSurfaceCuts() {
    func ask(_ command: String) -> LiveAsk {
      let choices = [ApprovalChoice(effect: .allowOnce, id: "a"), ApprovalChoice(effect: .deny, id: "d")]
      return LiveAsk(atMs: 0, content: .approval(.init(action: .command, choices: choices, partial: false, subject: command, tool: "Bash")), others: 0, request: "r", session: "s")
    }
    let short = ask("npm test").replies(on: .island, guarded: false)
    #expect(short.buttons.map(\.allows) == [true, false] && !short.mustRead)
    for long in [String(repeating: "x", count: 85), "un\ndeux\ntrois"] {
      let cut = ask(long).replies(on: .island, guarded: false)
      #expect(cut.buttons.map(\.allows) == [false] && cut.mustRead)
    }
    #expect(!ask(String(repeating: "x", count: 60)).replies(on: .island, guarded: false).mustRead)
    #expect(ask(String(repeating: "x", count: 60)).replies(on: .widget, guarded: false).mustRead)
    let guarded = ask("npm test").replies(on: .island, guarded: true)
    #expect(guarded.buttons.map(\.allows) == [false] && guarded.mustRead)
    let many = LiveAsk(atMs: 0, content: .question(.init(id: "q", options: ["1", "2", "3"], partial: false, text: "Quand ?")), others: 0, request: "r", session: "s")
    #expect(many.replies(on: .island, guarded: false).buttons.count == 3 && many.replies(on: .widget, guarded: false).mustRead)
    #expect(!many.replies(on: .island, guarded: true).mustRead)
  }

  @Test func readsGitHubText() {
    #expect(readable("<!-- modèle -->\nBonjour<br>à <b>tous</b> et `<b>`\n\n\n\nfin") == "Bonjour\nà tous et `<b>`\n\nfin")
  }

  @Test func sortsPullRequests() throws {
    let groups = PullGroups(try Fixtures.load("pulls"))
    #expect(groups.asked.map(\.pull.number) == [14] && groups.mine.map(\.pull.number) == [12] && groups.others.map(\.pull.number) == [15, 9])
    #expect(groups.asked[0].pull.standing == .yours && groups.mine[0].pull.standing == .failed)
    #expect(groups.others.map(\.pull.standing) == [.approved, .draft])
    let detail: PullDetail = try Fixtures.load("pull-15")
    #expect(detail.standing == .approved)
  }
}

@Suite struct DemoTests {
  let api = RelayAPI(DemoServer(folder: Fixtures.folder, pace: .zero))

  @Test func answersEveryScreen() async throws {
    let sessions = try await api.sessions()
    #expect(sessions.count == 7 && sessions.contains { $0.state == .interrupted })
    for session in sessions where session.kind.talks { #expect(try await api.chat(session.id).items.isEmpty == false) }
    for project in try await api.projects() {
      #expect(try await api.project(project.id).name == project.name)
      #expect(try await api.graph(project.id).commits.isEmpty == false)
      _ = try await api.branches(project.id)
    }
    for found in PullGroups(try await api.pulls()).asked { _ = try await api.pull(found.project, found.pull.number) }
    _ = try await (api.health(), api.usage(), api.accounts(), api.tools(), api.assistants(), api.devices(), api.push())
    #expect(try await api.usage().daysAreRecent)
  }

  @Test func reactsToAnApproval() async throws {
    let live = try await api.live()
    #expect(live.waiting == 3 && live.working == 1 && live.lines[0].mood == .asking)
    let ask = try #require(live.ask)
    try await api.reply(ask.session, request: ask.request, .choice(.init(id: "allow")))
    await #expect(throws: Failure("request_closed")) { try await api.reply(ask.session, request: ask.request, .dismiss) }
    try await until { try await api.live().waiting == 2 }
    try await until { try await api.chat(ask.session).busy == false }
  }

  @Test func tellsWhatChanged() async throws {
    let socket = try await api.events()
    let session = try await api.create(CreateSession(cwd: "/home/demo", kind: .claude, name: "Essai"))
    guard case .text(let text) = try await socket.receive() else { Issue.record("texte attendu"); return }
    #expect(try RelayAPI.decode(ServerEvent.self, from: Data(text.utf8)) == .changed(.init(id: session.id, topic: .sessions)))
    try await api.say(session.id, "Bonjour")
    try await until {
      let chat = try await api.chat(session.id)
      return chat.items.count >= 3 && !chat.busy
    }
  }

  @Test func showsAnAppInDevelopment() async throws {
    let site = try #require(await api.sites().first)
    for (path, page) in [("/", "accueil"), ("/tarifs", "tarifs")] {
      let socket = try await api.reach(site.port)
      // Une demande peut arriver en morceaux.
      for part in ["GET \(path) HTT", "P/1.1\r\nHost: localhost\r\n\r\n"] { try await socket.send(.data(Data(part.utf8))) }
      guard case .data(let answer) = try await socket.receive() else { Issue.record("page attendue"); return }
      let text = String(decoding: answer, as: UTF8.self)
      #expect(text.hasPrefix("HTTP/1.1 200 OK") && text.contains("data-page=\"\(page)\""))
      await #expect(throws: (any Error).self) { try await socket.receive() }
    }
  }

  @Test func sendsPictures() async throws {
    let first = try await api.add(image: Data([1]), to: "demo-1")
    let second = try await api.add(image: Data([2]), to: "demo-1")
    #expect(first.id != second.id)
    try await api.say("demo-1", "Comme sur ces captures", images: [first.id, second.id])
    let said = try await api.chat("demo-1").items.compactMap { if case .user(let said) = $0.content { said } else { nil } }
    #expect(said.last == .init(images: 2, text: "Comme sur ces captures"))
  }

  @Test func sendsWhatWaitsOneByOne() async throws {
    let id = try await api.create(CreateSession(cwd: "/home/demo", kind: .claude)).id
    // En pause, rien ne part ; retirée, une demande ne part jamais.
    try await api.say(id, "Première")
    _ = try await api.enqueue(id, AddToQueue(text: "Deuxième"))
    _ = try await api.pauseQueue(id, true)
    let queue = try await api.enqueue(id, AddToQueue(text: "Retirée"))
    #expect(queue.items.map(\.text).last == "Retirée")
    #expect(try await api.unqueue(id, #require(queue.items.last).id).items.contains { $0.text == "Retirée" } == false)
    await #expect(throws: Failure("queued_message_not_found")) { try await api.unqueue(id, "inconnue") }
    _ = try await api.enqueue(id, AddToQueue(text: "Troisième"))
    _ = try await api.pauseQueue(id, false)
    try await until {
      let chat = try await api.chat(id)
      return try await api.queue(id).items.isEmpty && !chat.busy && chat.items.count >= 9
    }
    let said = try await api.chat(id).items.compactMap { if case .user(let said) = $0.content { said.text } else { nil } }
    #expect(said == ["Première", "Deuxième", "Troisième"])
    #expect(try await api.sessions().first { $0.id == id }?.queued == 0)
  }

  @Test func opensASessionInItsOwnCopy() async throws {
    let project = try #require(try await api.projects().first)
    let one = try await api.create(CreateSession(copy: NewCopy(name: "Page d’été"), cwd: project.path, kind: .claude))
    #expect(one.name == "Page d’été" && one.projectPath == project.path && one.place == project.name)
    #expect(one.belongs(to: project.path) && !one.isInside(project.path) && !one.belongs(to: project.path + "-autre"))
    #expect(try await api.project(project.id).worktrees.contains { $0.path == one.cwd && $0.branch == "page-d-ete" })
    await #expect(throws: Failure("copy_in_use")) { try await api.removeCopy(project.id, one.cwd) }
    try await api.close(one.id)
    _ = try await api.removeCopy(project.id, one.cwd)
    #expect(try await !api.project(project.id).worktrees.contains { $0.path == one.cwd })
  }

  @Test func savesOnlyWhatWasRead() async throws {
    let project = try #require(try await api.projects().first { $0.name == "atelier-velo" })
    let read = try await api.changes(project.id)
    #expect(read.files.count == 3 && read.files.allSatisfy { !$0.patch.isEmpty })
    let first = try #require(read.files.first)
    let stale = CommitChanges(files: [ReadFile(path: first.path, stamp: "ancien")], head: read.head, message: "Non")
    await #expect(throws: Failure("changes_moved")) { try await api.commit(project.id, stale) }
    let made = try await api.commit(project.id, CommitChanges(files: [ReadFile(path: first.path, stamp: first.stamp)], head: read.head, message: "Créneaux\n\nDétail"))
    #expect(made.subject == "Créneaux")
    let left = try await api.changes(project.id)
    #expect(left.head == made.hash && left.files.map(\.path) == Array(read.files.map(\.path).dropFirst()))
    let detail = try await api.project(project.id)
    #expect(detail.files.count == 2 && detail.git?.lastCommit?.subject == "Créneaux")
    #expect(try await api.projects().first { $0.id == project.id }?.git?.untracked == 1)
    #expect(try await api.changes(project.id, in: "/home/demo/copies/entretien-hiver").files.isEmpty)
  }

  @Test func gathersATeamAroundItsLead() async throws {
    let project = try #require(try await api.projects().first)
    let lead = try await api.create(CreateSession(cwd: project.path, kind: .claude, team: true))
    try await api.say(lead.id, "Refais le site")
    try await until { try await api.sessions().count { $0.lead == lead.id } == 2 }
    // Celle qui dirige est prévenue sans rien demander.
    try await until {
      let said = try await api.chat(lead.id).items.compactMap { if case .user(let said) = $0.content { said.text } else { nil } }
      return said.contains("Relay : « Page des tarifs » a rendu la main (branche page-des-tarifs).") && said.count == 3
    }
    let order = try await api.sessions().byTeam
    let at = try #require(order.firstIndex { $0.id == lead.id })
    #expect(order.dropFirst(at + 1).prefix(2).allSatisfy { $0.lead == lead.id } && order.count == 10)
    // Sa tête fermée, un agent reste dans la liste.
    try await api.close(lead.id)
    #expect(try await api.sessions().byTeam.count { $0.lead == lead.id } == 2)
  }

  @Test func remembersTheVoiceServiceButNotItsKey() async throws {
    #expect(try await api.voice().voice == nil)
    let kept = try await api.set(voice: SetVoice(key: "secret", language: "fr", service: .openai)).voice
    #expect(kept?.hasKey == true && kept?.service == .openai)
    #expect(try await !api.transcript(of: Data()).isEmpty)
    #expect(try await api.removeVoice().voice == nil)
  }

  @Test func mergesAPullRequest() async throws {
    let pull = try await api.pull("projet-atelier-velo", 15)
    _ = try await api.merge("projet-atelier-velo", 15, MergePull(head: pull.head, method: .squash))
    #expect(try await api.pull("projet-atelier-velo", 15).state == .merged)
    #expect(try await !PullGroups(api.pulls()).others.contains { $0.pull.number == 15 })
  }

  @Test func drawsTheTerminalAtTheWidthOfTheScreen() async throws {
    let socket = try await api.terminal("demo-1", columns: 44, rows: 40, epoch: nil, since: nil)
    guard case .text(let hello) = try await socket.receive(), case .text = try await socket.receive(), case .data(let data) = try await socket.receive() else { Issue.record("écran attendu"); return }
    #expect(hello.contains("\"cols\":44"))
    let screen = String(decoding: try #require(TerminalFrame(data)).bytes, as: UTF8.self).replacing(/\u{1b}\[[\d;]*[A-Za-z]/, with: "")
    let lines = screen.split(separator: "\r\n")
    #expect(lines.count > 6 && lines.allSatisfy { $0.count <= 44 })
  }

  @Test func echoesTheTerminal() async throws {
    let socket = try await api.terminal("demo-5", columns: 60, rows: 30, epoch: nil, since: nil)
    _ = try await (socket.receive(), socket.receive())
    guard case .data(let first) = try await socket.receive() else { Issue.record("octets attendus"); return }
    #expect(TerminalFrame(first)?.kind == .snapshot)
    try await socket.send(.data(Data("ls".utf8)))
    guard case .data(let echo) = try await socket.receive() else { Issue.record("octets attendus"); return }
    #expect(TerminalFrame(echo)?.bytes == Data("ls".utf8))
  }

  func until(_ ready: () async throws -> Bool) async throws {
    for _ in 0..<200 {
      if try await ready() { return }
      try await Task.sleep(for: .milliseconds(10))
    }
    Issue.record("trop long")
  }
}

extension Usage {
  var daysAreRecent: Bool { accounts.flatMap(\.daily).allSatisfy { $0.date > "2026-11" } }
}
