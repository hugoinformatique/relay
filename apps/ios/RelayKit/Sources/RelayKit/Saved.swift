import Foundation

/// Les demandes enregistrées : lesquelles proposer, et comment elles rejoignent le brouillon.
public enum Saved {
  public static func inside(_ path: String, _ project: String) -> Bool { path == project || path.hasPrefix("\(project)/") }

  private static func plain(_ text: String) -> String {
    text.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: Format.french)
  }

  /// Celles du projet d'abord, puis celles de partout ; celles d'un autre projet ne sont pas proposées.
  public static func offered(_ prompts: [SavedPrompt], folders: [String], typed: String = "") -> [SavedPrompt] {
    let words = plain(typed).split(separator: " ")
    let matching = prompts.filter { prompt in
      let all = plain("\(prompt.name) \(prompt.text)")
      return words.allSatisfy { all.contains($0) }
    }
    let here = matching.filter { prompt in prompt.projectPath.map { project in folders.contains { inside($0, project) } } ?? false }
    return here + matching.filter { $0.projectPath == nil }
  }

  /// La demande choisie s'ajoute au brouillon, sans l'effacer.
  public static func added(_ draft: String, _ text: String) -> String {
    var kept = draft
    while kept.last?.isWhitespace == true { kept.removeLast() }
    return kept.isEmpty ? text : "\(kept)\n\n\(text)"
  }

  /// Retire ce que `added` avait ajouté, sans toucher au reste. Un brouillon retouché reste tel quel.
  public static func removed(_ draft: String, _ text: String) -> String {
    if draft == text { return "" }
    let tail = "\n\n\(text)"
    return draft.hasSuffix(tail) ? String(draft.dropLast(tail.count)) : draft
  }
}
