import Foundation

/// Où travaille une session, et avec qui.
extension Session {
  public func isInside(_ folder: String) -> Bool { Self.path(cwd, isInside: folder) }

  /// Une copie de travail est rangée ailleurs, mais compte pour son projet.
  public func belongs(to project: String) -> Bool { isInside(project) || projectPath.map { Self.path($0, isInside: project) } ?? false }

  /// Le nom du projet, et non celui de sa copie.
  public var place: String { Format.name(of: projectPath ?? cwd) }

  private static func path(_ path: String, isInside folder: String) -> Bool { path == folder || path.hasPrefix(folder + "/") }
}

extension [Session] {
  /// Chaque session, puis les agents qu'elle dirige. Un agent dont la tête n'est pas dans la liste reste à sa place.
  public var byTeam: [Session] {
    let known = Set(map(\.id))
    let teams = Dictionary(grouping: filter { $0.lead.map(known.contains) ?? false }) { $0.lead ?? "" }
    return filter { $0.lead.map(known.contains) != true }.flatMap { [$0] + (teams[$0.id] ?? []) }
  }
}
