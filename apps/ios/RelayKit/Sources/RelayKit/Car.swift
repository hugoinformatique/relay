import Foundation

/// L'écran de la voiture : ce qu'il montre et ce qu'il dit, sans CarPlay. Rien à lire en conduisant : des noms
/// et des états, jamais le texte d'une réponse.
public enum Car {
  public struct Line: Hashable, Sendable, Identifiable {
    public var id: String
    public var name: String
    public var detail: String
  }

  /// Un écran sans conversation dit pourquoi.
  public struct Notice: Hashable, Sendable {
    public var title: String
    public var hint: String
    public init(_ title: String, _ hint: String = "") { (self.title, self.hint) = (title, hint) }
  }

  public enum List: Hashable, Sendable {
    case notice(Notice)
    case conversations([Line])
  }

  /// La liste reste courte : on la choisit d'un coup d'œil.
  public static let most = 8

  /// - Parameters:
  ///   - locked: Face ID à l'ouverture. Comme pour Siri, rien ne se lit ni ne s'envoie alors.
  ///   - sessions: `nil` tant que le serveur n'a pas répondu.
  ///   - failure: la dernière lecture a échoué : mieux vaut le dire qu'afficher une liste périmée.
  public static func list(locked: Bool, hasServer: Bool, sessions: [Session]?, failure: Failure?) -> List {
    if locked { return .notice(Notice("Relay est verrouillé par Face ID", "Rien n’est disponible en voiture")) }
    if !hasServer { return .notice(Notice("Aucun serveur relié", "Reliez-le depuis l’iPhone, à l’arrêt")) }
    if let failure { return .notice(notice(failure)) }
    guard let sessions else { return .notice(Notice("Chargement")) }
    let open = sessions.filter { $0.kind.talks && $0.state == .running }.sorted {
      $0.waiting != $1.waiting ? $0.waiting : ($0.lastActivityMs ?? $0.createdAtMs) > ($1.lastActivityMs ?? $1.createdAtMs)
    }
    if open.isEmpty { return .notice(Notice("Aucune conversation ouverte", "Lancez un agent depuis l’iPhone ou le Mac")) }
    return .conversations(open.prefix(most).map { session in
      Line(id: session.id, name: session.name, detail: session.waiting ? "Vous attend" : session.working == true ? "Au travail" : session.place)
    })
  }

  /// Ce qui a arrêté la conversation ou la lecture, en deux lignes.
  public static func notice(_ failure: Failure) -> Notice {
    Notice(failure.what, failure.isOffline ? "Vérifiez Tailscale sur l’iPhone" : "À régler sur l’iPhone, à l’arrêt")
  }

  /// Les étapes affichées. CarPlay n'en accepte pas plus de cinq.
  public enum State: String, CaseIterable, Sendable {
    case listening, working, speaking, paused
    /// Une demande attend : elle ne se règle ni à la voix ni en voiture.
    case decide

    public func title(tool: String) -> String {
      switch self {
      case .listening: "Relay écoute"
      case .working: "\(tool) travaille"
      case .speaking: "Relay parle"
      case .paused: "En pause"
      case .decide: "À décider sur l’iPhone, à l’arrêt"
      }
    }

    /// Le geste qu'offre l'étape, en plus d'arrêter. Aucun ne répond à une demande.
    public var action: String? {
      switch self {
      case .listening: "J’ai fini"
      case .speaking: "Interrompre"
      case .paused: "Reprendre"
      case .working, .decide: nil
      }
    }
  }

  /// Ce que la voiture fait d'une étape de la conversation.
  public enum Step: Hashable, Sendable {
    /// Le micro n'est pas encore prêt : rien à montrer.
    case opening
    case show(State)
    case over
    case trouble(Notice)
  }

  public static func step(_ phase: Talk.Phase) -> Step {
    switch phase {
    case .starting: .opening
    case .listening: .show(.listening)
    case .sending, .waiting: .show(.working)
    case .speaking: .show(.speaking)
    case .paused: .show(.paused)
    case .screen: .show(.decide)
    case .off: .over
    case .unset(let failure), .failed(let failure): .trouble(notice(failure))
    }
  }
}
