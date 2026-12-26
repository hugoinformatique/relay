import Foundation

/// Où en est une pull request, en une phrase. Ce qui bloque passe avant le reste, comme dans l'app Mac.
public enum PullStanding: String, Sendable {
  case merged = "Fusionnée"
  case closed = "Fermée sans fusion"
  case draft = "Brouillon"
  case conflict = "Conflit à régler"
  case failed = "Vérifications en échec"
  case changes = "Changements demandés"
  case running = "Vérifications en cours"
  case expected = "Attend une relecture"
  case yours = "Attend votre avis"
  case approved = "Prête à fusionner"
  case clear = "Rien ne la bloque"
  case unknown = "Ouverte"

  public enum Tone: Sendable { case good, bad, plain }
  public var tone: Tone {
    switch self {
    case .conflict, .failed, .changes: .bad
    case .approved, .merged: .good
    default: .plain
    }
  }
}

func standing(state: PullState, draft: Bool, conflict: Bool?, checks: CheckState?, decision: PullDecision?, asked: Bool) -> PullStanding {
  if state == .merged { return .merged }
  if state == .closed { return .closed }
  if draft { return .draft }
  if conflict == true { return .conflict }
  if checks == .failed { return .failed }
  if decision == .changesRequested { return .changes }
  if checks == .running { return .running }
  if decision == .required { return asked ? .yours : .expected }
  // GitHub n'a pas fini son calcul : ne rien promettre.
  if conflict == nil { return .unknown }
  return decision == .approved ? .approved : .clear
}

extension Pull {
  public var standing: PullStanding {
    RelayKit.standing(state: state, draft: draft, conflict: conflict, checks: checks, decision: decision, asked: asked)
  }
}

extension PullDetail {
  public var standing: PullStanding {
    RelayKit.standing(state: state, draft: draft, conflict: conflict, checks: checks, decision: decision, asked: asked)
  }

  /// GitHub accepterait cette fusion maintenant, de la part de ce compte.
  public var isMergeable: Bool {
    state == .open && canMerge && !mergePending && !methods.isEmpty && (merge == .ready || merge == .unstable)
  }

  /// Une personne au moins a approuvé la version affichée.
  public var isApproved: Bool { opinions.contains { $0.verdict == .approve && !$0.outdated } }

  /// Ce qui empêche la fusion, ou ce qui la permet.
  public var mergeSentence: String {
    if state == .merged { return "Fusionnée dans \(base)" }
    if state == .closed { return "Fermée sans être fusionnée" }
    if mergePending { return "Fusion demandée : GitHub la fera dès que ses règles le permettent" }
    if !canMerge { return "Votre compte n’a pas le droit de fusionner dans ce dépôt" }
    return switch merge {
    case .ready, .unstable: "Aucun conflit avec \(base)"
    case .blocked: "Les règles du dépôt n’autorisent pas encore la fusion"
    case .behind: "En retard sur \(base), dont les derniers changements manquent ici"
    case .conflict: "Conflit avec \(base) : les mêmes lignes ont changé des deux côtés"
    case .draft: "Encore un brouillon, pas prêt à être fusionné"
    case .unknown: "GitHub calcule encore si la fusion est possible"
    }
  }
}

/// Une pull request et le projet du serveur où la retrouver.
public struct FoundPull: Hashable, Sendable, Identifiable {
  public var pull: Pull
  public var project: String
  public var repository: String
  public var id: String { "\(repository)#\(pull.number)" }
}

public struct PullGroups: Hashable, Sendable {
  /// Une relecture est demandée au compte connecté.
  public var asked: [FoundPull] = []
  public var mine: [FoundPull] = []
  public var others: [FoundPull] = []

  public init(_ pulls: Pulls) {
    for repository in pulls.repositories {
      guard let project = repository.projects.first else { continue }
      for pull in repository.pulls {
        let found = FoundPull(pull: pull, project: project, repository: repository.name)
        if pull.mine { mine.append(found) } else if pull.asked { asked.append(found) } else { others.append(found) }
      }
    }
    let latest: (FoundPull, FoundPull) -> Bool = { ($0.pull.updatedAtMs ?? 0) > ($1.pull.updatedAtMs ?? 0) }
    asked.sort(by: latest)
    mine.sort(by: latest)
    others.sort(by: latest)
  }

  public var isEmpty: Bool { asked.isEmpty && mine.isEmpty && others.isEmpty }
}

/// Texte écrit sur GitHub, sans les commentaires et balises HTML. Le code reste tel quel.
public func readable(_ body: String) -> String {
  let html = /(```[\s\S]*?(?:```|$)|`[^`\n]*`)|<!--[\s\S]*?(?:-->|$)|(<br\s*\/?>)|<\/?(?:details|summary|sub|sup|picture|source|img|p|div|span|a|b|i|u|strong|em|kbd|table|thead|tbody|tr|td|th|h[1-6]|ul|ol|li|hr|center|font)\b[^>]*>/
    .ignoresCase()
  // GitHub écrit en HTML les captures collées : sans cela, elles disparaîtraient avec les balises.
  let image = /(```[\s\S]*?(?:```|$)|`[^`\n]*`)|<img\b[^>]*>/.ignoresCase()
  let pictured = body.replacing(image) { match -> String in
    if let code = match.output.1 { return String(code) }
    let tag = String(match.output.0)
    guard let source = tag.firstMatch(of: /\bsrc\s*=\s*["']([^"']*)/.ignoresCase())?.output.1, !source.isEmpty else { return "" }
    let name = tag.firstMatch(of: /\balt\s*=\s*["']([^"']*)/.ignoresCase())?.output.1 ?? ""
    return "![\(name.filter { $0 != "[" && $0 != "]" })](\(source))"
  }
  return pictured.replacing(html) { match in match.output.1.map(String.init) ?? (match.output.2 == nil ? "" : "\n") }
    .replacing(/\n{3,}/, with: "\n\n")
    .trimmingCharacters(in: .whitespacesAndNewlines)
}
