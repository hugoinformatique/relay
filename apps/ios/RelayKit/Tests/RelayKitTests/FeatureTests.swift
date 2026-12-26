import Foundation
import Testing
@testable import RelayKit

/// Les règles des tâches programmées, des demandes, du retour en arrière et des tickets : les mêmes que sur le Mac.
@Suite struct FeatureTests {
  let zone = TimeZone(identifier: "Europe/Paris")!

  private func date(_ year: Int, _ month: Int, _ day: Int, _ hour: Int = 12, _ minute: Int = 0) -> Date {
    Format.calendar(zone).date(from: DateComponents(year: year, month: month, day: day, hour: hour, minute: minute))!
  }

  private func weekly(_ days: [Weekday], _ at: String) -> Rhythm { .weekly(.init(at: at, days: days)) }

  @Test func rhythmReadsAsASentence() {
    let now = date(2026, 12, 26)
    #expect(Planning.text(weekly(Planning.week, "09:05"), now: now, zone: zone) == "tous les jours à 09:05")
    #expect(Planning.text(weekly([.friday, .monday, .tuesday, .wednesday, .thursday], "08:30"), now: now, zone: zone) == "du lundi au vendredi à 08:30")
    #expect(Planning.text(weekly([.thursday, .monday], "18:30"), now: now, zone: zone) == "le lundi et le jeudi à 18:30")
    #expect(Planning.text(.monthly(.init(at: "08:00", day: 1)), now: now, zone: zone) == "le 1er du mois à 08:00")
    #expect(Planning.text(.once(.init(atMs: Format.ms(date(2027, 1, 1, 17, 10)))), now: now, zone: zone) == "une fois le 1er janvier 2027 à 17:10")
  }

  @Test func momentsAreNamedFromToday() {
    let now = date(2026, 12, 26, 23, 30)
    func said(_ at: Date) -> String { Planning.moment(ms: Format.ms(at), now: now, zone: zone) }
    #expect(said(date(2026, 12, 26, 9)) == "aujourd’hui à 09:00")
    #expect(said(date(2026, 12, 27, 0, 15)) == "demain à 00:15")
    #expect(said(date(2026, 12, 25, 23, 59)) == "hier à 23:59")
    #expect(said(date(2026, 12, 29, 9)) == "le mardi 29 décembre à 09:00")
  }

  @Test func theNextRunFollowsTheRhythm() {
    // Le samedi 26 décembre 2026, à midi.
    let now = date(2026, 12, 26)
    func next(_ rhythm: Rhythm, _ from: Date? = nil) -> Int? { Planning.next(rhythm, now: from ?? now, zone: zone) }
    #expect(next(weekly([.monday], "08:30")) == Format.ms(date(2026, 12, 28, 8, 30)))
    #expect(next(weekly([.saturday], "11:00")) == Format.ms(date(2027, 1, 2, 11)))
    #expect(next(weekly([.saturday], "13:00")) == Format.ms(date(2026, 12, 26, 13)))
    // Un mois plus court passe son dernier jour.
    #expect(next(.monthly(.init(at: "09:00", day: 31)), date(2027, 2, 1)) == Format.ms(date(2027, 2, 28, 9)))
    #expect(next(.once(.init(atMs: Format.ms(now) - 1))) == nil)
    #expect(next(weekly([], "09:00")) == nil)
  }

  @Test func anOutcomeSaysWhy() {
    func run(_ outcome: RoutineOutcome, _ reason: String?) -> String {
      Planning.outcome(RoutineRun(atMs: 0, id: "p", outcome: outcome, reason: reason))
    }
    #expect(run(.done, nil) == "Terminé")
    #expect(run(.skipped, "server_off") == "Passage manqué : le serveur était éteint")
    #expect(run(.failed, "account_logged_out") == "Échec : Ce compte est déconnecté")
    #expect(run(.failed, "nouveau_code") == "Échec : cause non précisée, code nouveau_code")
  }

  @Test func theDayIsNamedAndMoves() {
    let now = date(2026, 12, 26)
    #expect(DayReport.title("2026-12-26", now: now, zone: zone) == "Samedi 26 décembre")
    #expect(DayReport.title("2027-01-01", now: now, zone: zone) == "Vendredi 1er janvier 2027")
    #expect(DayReport.shift("2027-01-01", by: -1, zone: zone) == "2026-12-31")
    #expect(DayReport.shift("2027-03-28", by: 1, zone: zone) == "2027-03-29")
  }

  @Test func savedRequestsStayInTheirProject() {
    func prompt(_ name: String, _ project: String?) -> SavedPrompt {
      SavedPrompt(name: name, projectPath: project, text: "Relis les tests", createdAtMs: 0, id: name)
    }
    let all = [prompt("Partout", nil), prompt("Vélo", "/p/velo"), prompt("Facture", "/p/facture"), prompt("Voisin", "/p/vel")]
    #expect(Saved.offered(all, folders: ["/p/velo/sous"]).map(\.name) == ["Vélo", "Partout"])
    #expect(Saved.offered(all, folders: ["/p/velo"], typed: "velo TESTS").map(\.name) == ["Vélo"])
  }

  @Test func aSavedRequestNeverErasesTheDraft() {
    #expect(Saved.added("  ", "Relis") == "Relis")
    #expect(Saved.added("Avant tout,\n", "Relis") == "Avant tout,\n\nRelis")
    #expect(Saved.removed("Avant tout,\n\nRelis", "Relis") == "Avant tout,")
    #expect(Saved.removed("Relis", "Relis") == "")
    // Retouché par l'utilisateur, il reste tel quel.
    #expect(Saved.removed("Relis bien", "Relis") == "Relis bien")
  }

  private func asked(_ id: String, _ text: String, at: Int) -> ChatItem {
    ChatItem(atMs: at, content: .user(.init(images: 0, text: text)), id: id, order: 1)
  }

  private func point(_ id: String, _ text: String, at: Int, kind: PointKind = .request) -> RestorePoint {
    RestorePoint(atMs: at, id: id, kind: kind, text: text)
  }

  @Test func aPointBelongsToTheRequestOnlyWithoutDoubt() {
    let items = [asked("a", "Ajoute  le samedi [Image #1]", at: 100_000), asked("b", "Continue", at: 500_000), asked("c", "Continue", at: 505_000)]
    let found = Rewind.anchors([point("p1", "Ajoute le samedi", at: 99_000), point("p2", "Continue", at: 499_000)], items)
    #expect(found == ["a": "p1"])
    // Trop loin dans le temps, ou un état d'avant retour : rien à proposer sur la demande.
    #expect(Rewind.anchors([point("p", "Ajoute le samedi", at: 300_000)], items).isEmpty)
    #expect(Rewind.anchors([point("p", "Ajoute le samedi", at: 99_000, kind: .restore)], items).isEmpty)
    let long = String(repeating: "a", count: 300)
    #expect(Rewind.anchors([point("p", String(long.prefix(198)), at: 1_000)], [asked("l", long, at: 1_500)]) == ["l": "p"])
  }

  @Test func theDraftNamesTheFilesWhenTheyAreFew() {
    #expect(Rewind.draft(files: ["a.ts", "b.ts"], total: 2) == "Les fichiers sont revenus à l’état d’avant : a.ts, b.ts. Relis-les avant de continuer.")
    #expect(Rewind.draft(files: ["a.ts"], total: 12).contains("12 fichiers ont changé"))
  }

  @Test func ticketsGivenToYouComeFirst() throws {
    let issues = try RelayAPI.decode(Issues.self, from: Fixtures.data("issues"))
    let groups = TicketGroups(issues)
    #expect(groups.mine.map(\.ticket.number) == [21])
    #expect(groups.others.map(\.ticket.number) == [18])
  }
}

@Suite struct DemoFeatureTests {
  let api = RelayAPI(DemoServer(folder: Fixtures.folder, pace: .zero))

  @Test func aTaskIsScheduledRunStoppedAndRemoved() async throws {
    let before = try await api.routines()
    var settings = before[0].settings
    settings.name = "Nouvelle"
    let made = try await api.create(routine: settings)
    #expect(made.nextAtMs != nil)
    let run = try await api.run(routine: made.id)
    let session = try #require(run.runs.first?.sessionId)
    #expect(try await api.sessions().contains { $0.id == session })
    settings.enabled = false
    #expect(try await api.update(routine: made.id, settings).nextAtMs == nil)
    try await api.remove(routine: made.id)
    #expect(try await api.routines().map(\.id) == before.map(\.id))
  }

  @Test func savedRequestsAreKept() async throws {
    let count = try await api.prompts().count
    let made = try await api.create(prompt: PromptSettings(name: "Nom", text: "Texte"))
    _ = try await api.update(prompt: made.id, PromptSettings(name: "Autre", text: "Texte"))
    #expect(try await api.prompts().last?.name == "Autre")
    try await api.remove(prompt: made.id)
    #expect(try await api.prompts().count == count)
  }

  @Test func goingBackCanBeUndone() async throws {
    let points = try await api.points("demo-4").items
    let request = try #require(points.first)
    // La démonstration rapproche l'état de la demande qu'elle montre.
    #expect(Rewind.anchors(points, try await api.chat("demo-4").items).values.contains(request.id))
    #expect(try await api.point("demo-4", request.id).files.isEmpty == false)
    let restored = try await api.restore("demo-4", request.id)
    #expect(try await api.points("demo-4").items.first == restored.undo)
    _ = try await api.restore("demo-4", restored.undo.id)
  }

  @Test func wordsAreFoundAndAPastConversationReopens() async throws {
    let found = try await api.search("tva").conversations
    #expect(found.first?.sessionId == "demo-4")
    #expect(found.first?.hits.first?.matched == "TVA")
    let past = try #require(try await api.search("liens du site").conversations.first { $0.sessionId == nil })
    let session = try await api.open(conversation: OpenConversation(conversationId: past.conversationId, kind: past.kind))
    #expect(try await api.chat(session.id).items.isEmpty == false)
    #expect(try await api.search("zzzz").conversations.isEmpty)
  }

  @Test func theDayAndTheTicketsAnswer() async throws {
    let today = DayReport.day(.now)
    #expect(try await api.digest(day: today, timezone: "Europe/Paris").projects.isEmpty == false)
    #expect(try await api.digest(day: DayReport.shift(today, by: -1), timezone: "Europe/Paris").projects.isEmpty)
    let ticket = try #require(TicketGroups(try await api.issues()).mine.first)
    let session = try await api.start(issue: ticket.ticket.number, in: ticket.project, StartIssue(kind: .claude))
    #expect(try await api.issue(ticket.project, ticket.ticket.number).sessionId == session.id)
  }
}
