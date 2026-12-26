import Foundation

/// Ce que la montre et l'iPhone se disent. Aucun jeton, aucune adresse : la montre ne joint jamais le
/// serveur. Pas de date en millisecondes non plus : sur les montres à 32 bits, elle ne tient pas dans un `Int`.
public struct WristState: Codable, Hashable, Sendable {
  /// Identifiant du serveur regardé par l'iPhone, absent tant qu'aucun n'est relié.
  public var server: String?
  /// La plus utile d'abord : une question, sinon ce qui vient de finir, sinon la plus récente.
  public var sessions: [WristSession]
  /// Pourquoi la liste n'a pas pu être lue.
  public var trouble: String?

  public init(server: String? = nil, sessions: [WristSession] = [], trouble: String? = nil) {
    (self.server, self.sessions, self.trouble) = (server, sessions, trouble)
  }
}

public struct WristSession: Codable, Hashable, Sendable, Identifiable {
  public var id: String
  public var name: String
  public var folder: String?
  /// Absent : au repos.
  public var mood: LiveMood?
  /// Le dernier message, en quelques lignes.
  public var excerpt: String
  /// La dernière réponse, à lire à la couronne.
  public var reply: String
  public var ask: WristAsk?

  public init(id: String, name: String, folder: String? = nil, mood: LiveMood? = nil, excerpt: String = "", reply: String = "", ask: WristAsk? = nil) {
    (self.id, self.name, self.folder, self.mood) = (id, name, folder, mood)
    (self.excerpt, self.reply, self.ask) = (excerpt, reply, ask)
  }

  /// Ce que devient une phrase dictée : la réponse à la question posée quand elle en attend une, sinon
  /// un message pour la session.
  public func dictated(_ text: String) -> WristParcel.Action {
    guard let ask, let question = ask.question else { return .say(text) }
    return .reply(request: ask.request, .answers(.init(answers: [question: [text]])))
  }
}

public struct WristAsk: Codable, Hashable, Sendable {
  public var request: String
  public var title: String
  public var subject: String?
  /// Question à laquelle la voix peut répondre.
  public var question: String?
  /// Les réponses permises au poignet.
  public var replies: [QuickReply]
  /// Rien ne se décide ici : la demande se lit ou se confirme sur l'iPhone.
  public var onPhone: Bool

  public init(request: String, title: String, subject: String? = nil, question: String? = nil, replies: [QuickReply] = [], onPhone: Bool = false) {
    (self.request, self.title, self.subject) = (request, title, subject)
    (self.question, self.replies, self.onPhone) = (question, replies, onPhone)
  }

  /// La demande que le serveur met en avant : ses règles disent seules ce qui se règle sans ouvrir l'app.
  public init(_ ask: LiveAsk, guarded: Bool) {
    let replies = ask.quickReplies(guarded: guarded)
    var question: String?
    if case .question(let content) = ask.content, !content.partial { question = content.id }
    self.init(
      request: ask.request, title: ask.content.title, subject: ask.content.subject, question: question,
      replies: replies, onPhone: replies.isEmpty && question == nil)
  }
}

/// Un envoi de la montre. Son identifiant le suit partout : le même ne part jamais deux fois.
public struct WristParcel: Codable, Hashable, Sendable, Identifiable {
  public enum Action: Codable, Hashable, Sendable {
    case say(String)
    case reply(request: String, ChatReply)
  }

  public var id: UUID
  public var server: String
  public var session: String
  public var action: Action
  /// Ce que la montre affiche : le texte dicté, ou le bouton touché.
  public var label: String

  public init(id: UUID = UUID(), server: String, session: String, action: Action, label: String) {
    (self.id, self.server, self.session, self.action, self.label) = (id, server, session, action, label)
  }
}

public enum WristOutcome: Codable, Hashable, Sendable {
  case sent
  /// Gardé par le serveur : il partira quand l'outil aura fini.
  case queued
  /// Parti, sans réponse : il est peut-être arrivé. Ne jamais renvoyer tout seul.
  case uncertain
  /// Le serveur, ou une règle, dit non.
  case refused(String)
  /// Rien n'a quitté l'iPhone : réessayer est sans risque.
  case notSent(String)

  public var delivered: Bool { self == .sent || self == .queued }

  public var words: String {
    switch self {
    case .sent: "Envoyé"
    case .queued: "Mis à la suite"
    case .uncertain: "Envoi incertain : vérifiez la conversation"
    case .refused(let why), .notSent(let why): why
    }
  }
}

public struct WristReceipt: Codable, Hashable, Sendable {
  public var id: UUID
  public var outcome: WristOutcome

  public init(id: UUID, outcome: WristOutcome) { (self.id, self.outcome) = (id, outcome) }
}

public enum WristRequest: Codable, Hashable, Sendable {
  case state
  case deliver(WristParcel)
}

public struct WristAnswer: Codable, Hashable, Sendable {
  public var state: WristState?
  public var receipt: WristReceipt?

  public init(state: WristState? = nil, receipt: WristReceipt? = nil) { (self.state, self.receipt) = (state, receipt) }
}

/// WatchConnectivity ne transporte que des dictionnaires.
public enum WristPacket {
  private static let key = "relay"

  public static func pack(_ value: some Encodable) -> [String: Any] {
    (try? RelayAPI.encoder.encode(value)).map { [key: $0] } ?? [:]
  }

  public static func open<T: Decodable>(_ packet: [String: Any], as type: T.Type = T.self) -> T? {
    (packet[key] as? Data).flatMap { try? RelayAPI.decoder.decode(type, from: $0) }
  }
}
