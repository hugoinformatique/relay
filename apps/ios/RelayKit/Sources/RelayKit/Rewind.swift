import Foundation

/// Le retour en arrière : à quelle demande tient chaque état gardé, et ce qu'on dit à l'agent ensuite.
public enum Rewind {
  /// L'agent coupe le texte d'un point à 200 octets, à la frontière d'un caractère.
  private static let cut = 197
  /// Au-delà, le brouillon nomme le nombre plutôt que chaque fichier.
  private static let named = 8

  /// Comme l'agent : ni repères d'images, ni blancs en trop.
  private static func said(_ text: String) -> String {
    text.replacing(/\[Image #[^\]]*\]/, with: "").split(whereSeparator: \.isWhitespace).joined(separator: " ")
  }

  private static func same(_ point: RestorePoint, _ item: ChatItem) -> Bool {
    guard case .user(let asked) = item.content, point.kind == .request, let text = point.text, !text.isEmpty, let at = item.atMs else { return false }
    // Un état est pris juste avant l'envoi : la demande arrive au journal dans la foulée.
    let late = at - point.atMs
    guard late >= -10_000, late <= 120_000 else { return false }
    return text.utf8.count >= cut ? said(asked.text).hasPrefix(said(text)) : said(asked.text) == said(text)
  }

  /// Le point de chaque demande, quand il n'y a aucun doute : une demande pour un point et un point pour une
  /// demande. Sinon rien n'est proposé sur la demande, la liste suffit.
  public static func anchors(_ points: [RestorePoint], _ items: [ChatItem]) -> [String: String] {
    let asked = items.filter { if case .user = $0.content { true } else { false } }
    var found: [String: String] = [:]
    for item in asked {
      let matching = points.filter { same($0, item) }
      guard matching.count == 1, asked.filter({ same(matching[0], $0) }).count == 1 else { continue }
      found[item.id] = matching[0].id
    }
    return found
  }

  /// Message proposé pour prévenir l'agent. Il ne part jamais seul.
  public static func draft(files: [String], total: Int) -> String {
    total <= named && files.count == total
      ? "Les fichiers sont revenus à l’état d’avant : \(files.joined(separator: ", ")). Relis-les avant de continuer."
      : "Les fichiers sont revenus à l’état d’avant : \(total) fichiers ont changé. Relis ceux dont tu te sers avant de continuer."
  }

  public static func name(kind: PointKind, text: String?) -> String {
    kind == .restore ? "Avant un retour en arrière" : text ?? "Demande au texte indisponible"
  }
}
