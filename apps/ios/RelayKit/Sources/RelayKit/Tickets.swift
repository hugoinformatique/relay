/// Un ticket et le projet du serveur où le retrouver.
public struct FoundTicket: Identifiable, Hashable, Sendable {
  public var ticket: Ticket
  public var project: String
  public var repository: String
  public var id: String { ticket.url }
}

/// Les tickets confiés d'abord, chaque groupe du plus récemment modifié au plus ancien.
public struct TicketGroups: Sendable {
  public var mine: [FoundTicket] = []
  public var others: [FoundTicket] = []
  public var isEmpty: Bool { mine.isEmpty && others.isEmpty }

  public init(_ issues: Issues) {
    for repository in issues.repositories {
      guard let project = repository.projects.first else { continue }
      for ticket in repository.issues {
        let found = FoundTicket(ticket: ticket, project: project, repository: repository.name)
        if ticket.mine { mine.append(found) } else { others.append(found) }
      }
    }
    mine.sort { ($0.ticket.updatedAtMs ?? 0) > ($1.ticket.updatedAtMs ?? 0) }
    others.sort { ($0.ticket.updatedAtMs ?? 0) > ($1.ticket.updatedAtMs ?? 0) }
  }
}
