import Foundation

/// Porte au serveur ce qui vient de la montre ou d'une notification, une fois et une seule. Le même envoi
/// peut arriver deux fois : la montre le redonne quand la réponse s'est perdue.
public actor Courier {
  /// `outcome` absent : la requête est partie et rien n'a été noté depuis, l'app s'est arrêtée entre les deux.
  private struct Note: Codable {
    var id: UUID
    var outcome: WristOutcome?
  }

  private var notes: [Note]
  private let keep: @Sendable (Data) -> Void
  private var flights: [UUID: Task<WristOutcome, Never>] = [:]

  public init(saved: Data?, keep: @escaping @Sendable (Data) -> Void) {
    notes = saved.flatMap { try? JSONDecoder().decode([Note].self, from: $0) } ?? []
    self.keep = keep
  }

  /// `guarded` : Face ID est demandé avant d'autoriser.
  public func deliver(_ parcel: WristParcel, through api: RelayAPI?, guarded: Bool) async -> WristOutcome {
    if let flight = flights[parcel.id] { return await flight.value }
    if let note = notes.first(where: { $0.id == parcel.id }) { return note.outcome ?? .uncertain }
    guard let api else { return .refused("Ce serveur n’est plus relié à l’iPhone") }
    let flight = Task { await post(parcel, api, guarded) }
    flights[parcel.id] = flight
    let outcome = await flight.value
    flights[parcel.id] = nil
    return outcome
  }

  private func post(_ parcel: WristParcel, _ api: RelayAPI, _ guarded: Bool) async -> WristOutcome {
    // Ces lectures ne changent rien : leur échec laisse l'envoi intact.
    let session: Session?
    let live: Live?
    do {
      session = try await api.sessions().first { $0.id == parcel.session }
      if case .reply = parcel.action { live = try await api.live() } else { live = nil }
    } catch {
      return .notSent((error as? Failure)?.what ?? Failure.offline.what)
    }
    guard let session else { return .refused(Failure("session_not_found").what) }
    guard session.state == .running else { return .refused(Failure("session_interrupted").what) }

    if case .reply(let request, let reply) = parcel.action {
      guard let ask = live?.ask, ask.session == session.id, ask.request == request else {
        return .refused("La demande a changé. Regardez sur l’iPhone")
      }
      guard Self.permits(ask, reply, guarded: guarded) else { return .refused("Répondez sur l’iPhone") }
    }

    note(parcel.id, nil)
    do {
      let outcome: WristOutcome
      switch parcel.action {
      case .say(let text): outcome = try await say(text, to: session, api)
      case .reply(let request, let reply):
        try await api.reply(session.id, request: request, reply)
        outcome = .sent
      }
      note(parcel.id, outcome)
      return outcome
    } catch let failure as Failure where !["offline", "timeout", "invalid_response", "cancelled"].contains(failure.code) {
      forget(parcel.id)
      return .refused(failure.what)
    } catch {
      note(parcel.id, .uncertain)
      return .uncertain
    }
  }

  private func say(_ text: String, to session: Session, _ api: RelayAPI) async throws -> WristOutcome {
    func enqueue() async throws -> WristOutcome {
      _ = try await api.enqueue(session.id, AddToQueue(text: text))
      return .queued
    }
    // L'outil travaille : le serveur garde la demande pour après, iPhone éteint ou non.
    if session.working == true || session.waiting {
      // Un agent trop ancien n'a pas de file : le message se tape alors comme au terminal.
      do { return try await enqueue() } catch let failure as Failure where failure.code == "route_not_found" {}
    }
    do {
      try await api.say(session.id, text)
      return .sent
    } catch let failure as Failure where failure.code == "request_pending" || failure.code == "session_starting" {
      return try await enqueue()
    }
  }

  private static func permits(_ ask: LiveAsk, _ reply: ChatReply, guarded: Bool) -> Bool {
    if case .answers(let body) = reply, case .question(let question) = ask.content {
      return !question.partial && Array(body.answers.keys) == [question.id]
    }
    return ask.quickReplies(guarded: guarded).contains { $0.reply == reply }
  }

  private func note(_ id: UUID, _ outcome: WristOutcome?) {
    notes.removeAll { $0.id == id }
    notes.append(Note(id: id, outcome: outcome))
    if notes.count > 200 { notes.removeFirst(notes.count - 200) }
    save()
  }

  private func forget(_ id: UUID) {
    notes.removeAll { $0.id == id }
    save()
  }

  private func save() {
    if let data = try? JSONEncoder().encode(notes) { keep(data) }
  }
}
