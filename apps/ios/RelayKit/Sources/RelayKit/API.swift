// Écrit par apps/ios/scripts/types.mjs d'après api/openapi.json. Ne pas modifier à la main.

/// Compte : une CLI et son dossier de configuration.
public struct Account: Codable, Hashable, Sendable, Identifiable {
  public var configDir: String
  /// Vrai pour le compte utilisé quand on lance la CLI sans réglage.
  public var `default`: Bool
  public var id: String
  /// Identité renvoyée par la CLI, quand elle la donne.
  public var identity: String?
  public var label: String
  public var login: LoginState
  /// Fin de la connexion annoncée par la CLI. Codex n'en annonce pas.
  public var loginExpiresAtMs: Int?
  /// Abonnement renvoyé par la CLI, quand elle le donne.
  public var plan: String?
  public var tool: ToolId

  public init(configDir: String, `default`: Bool, id: String, identity: String? = nil, label: String, login: LoginState, loginExpiresAtMs: Int? = nil, plan: String? = nil, tool: ToolId) {
    self.configDir = configDir
    self.default = `default`
    self.id = id
    self.identity = identity
    self.label = label
    self.login = login
    self.loginExpiresAtMs = loginExpiresAtMs
    self.plan = plan
    self.tool = tool
  }

  enum CodingKeys: String, CodingKey {
    case configDir = "config_dir"
    case `default`
    case id
    case identity
    case label
    case login
    case loginExpiresAtMs = "login_expires_at_ms"
    case plan
    case tool
  }
}

public struct AccountUsage: Codable, Hashable, Sendable {
  public var accountId: String
  public var daily: [DailyUsage]
  public var plan: String?
  public var rateLimits: RateLimits?
  /// Durées des fenêtres déjà vues et arrivées à échéance depuis. Le compte y repart de zéro, sauf s'il
  /// a servi ailleurs entre-temps.
  public var renewedMinutes: [Int]
  public var tokens: TokenUsage?
  public var tool: ToolId

  public init(accountId: String, daily: [DailyUsage], plan: String? = nil, rateLimits: RateLimits? = nil, renewedMinutes: [Int] = [], tokens: TokenUsage? = nil, tool: ToolId) {
    self.accountId = accountId
    self.daily = daily
    self.plan = plan
    self.rateLimits = rateLimits
    self.renewedMinutes = renewedMinutes
    self.tokens = tokens
    self.tool = tool
  }

  enum CodingKeys: String, CodingKey {
    case accountId = "account_id"
    case daily
    case plan
    case rateLimits = "rate_limits"
    case renewedMinutes = "renewed_minutes"
    case tokens
    case tool
  }

  public init(from decoder: any Decoder) throws {
    let box = try decoder.container(keyedBy: CodingKeys.self)
    accountId = try box.decode(String.self, forKey: .accountId)
    daily = try box.decode([DailyUsage].self, forKey: .daily)
    plan = try box.decodeIfPresent(String.self, forKey: .plan)
    rateLimits = try box.decodeIfPresent(RateLimits.self, forKey: .rateLimits)
    renewedMinutes = try box.decodeIfPresent([Int].self, forKey: .renewedMinutes) ?? []
    tokens = try box.decodeIfPresent(TokenUsage.self, forKey: .tokens)
    tool = try box.decode(ToolId.self, forKey: .tool)
  }
}

public struct Accounts: Codable, Hashable, Sendable {
  public var accounts: [Account]
  /// Dossiers de configuration repérés mais pas encore ajoutés.
  public var detected: [DetectedAccount]

  public init(accounts: [Account], detected: [DetectedAccount]) {
    self.accounts = accounts
    self.detected = detected
  }
}

public struct AddToQueue: Codable, Hashable, Sendable {
  public var images: [String]
  /// Voir `QueuedMessage::resume`.
  public var resume: Bool
  /// Peut être vide si une image est jointe.
  public var text: String

  public init(images: [String] = [], resume: Bool = false, text: String) {
    self.images = images
    self.resume = resume
    self.text = text
  }

  enum CodingKeys: String, CodingKey {
    case images
    case resume
    case text
  }

  public init(from decoder: any Decoder) throws {
    let box = try decoder.container(keyedBy: CodingKeys.self)
    images = try box.decodeIfPresent([String].self, forKey: .images) ?? []
    resume = try box.decodeIfPresent(Bool.self, forKey: .resume) ?? false
    text = try box.decode(String.self, forKey: .text)
  }
}

public struct ApprovalChoice: Codable, Hashable, Sendable, Identifiable {
  public var effect: ChoiceEffect
  /// À renvoyer tel quel.
  public var id: String
  /// Ce qui sera retenu, pour `allow_session` et `allow_always` : dossier, commande.
  public var scope: String?

  public init(effect: ChoiceEffect, id: String, scope: String? = nil) {
    self.effect = effect
    self.id = id
    self.scope = scope
  }
}

/// Outil IA d'un autre éditeur que ceux de [`crate::tools`], ouvert tel quel dans un terminal : ni
/// chat, ni comptes, ni consommation.
public struct Assistant: Codable, Hashable, Sendable, Identifiable {
  public var homepage: String
  public var id: String
  public var installCommand: String
  public var installed: Bool
  public var name: String
  /// Fait pour les modèles de plusieurs éditeurs, pas seulement du sien.
  public var open: Bool
  public var path: String?
  /// `null` si Relay ne sait pas mettre à jour la copie trouvée.
  public var updateCommand: String?
  public var vendor: String
  public var version: String?

  public init(homepage: String, id: String, installCommand: String, installed: Bool, name: String, open: Bool, path: String? = nil, updateCommand: String? = nil, vendor: String, version: String? = nil) {
    self.homepage = homepage
    self.id = id
    self.installCommand = installCommand
    self.installed = installed
    self.name = name
    self.open = open
    self.path = path
    self.updateCommand = updateCommand
    self.vendor = vendor
    self.version = version
  }

  enum CodingKeys: String, CodingKey {
    case homepage
    case id
    case installCommand = "install_command"
    case installed
    case name
    case open
    case path
    case updateCommand = "update_command"
    case vendor
    case version
  }
}

public struct Branch: Codable, Hashable, Sendable {
  public var ahead: Int?
  public var behind: Int?
  public var current: Bool
  public var lastCommit: GitCommit?
  public var name: String
  public var remote: Bool
  public var upstream: String?

  public init(ahead: Int? = nil, behind: Int? = nil, current: Bool, lastCommit: GitCommit? = nil, name: String, remote: Bool, upstream: String? = nil) {
    self.ahead = ahead
    self.behind = behind
    self.current = current
    self.lastCommit = lastCommit
    self.name = name
    self.remote = remote
    self.upstream = upstream
  }

  enum CodingKeys: String, CodingKey {
    case ahead
    case behind
    case current
    case lastCommit = "last_commit"
    case name
    case remote
    case upstream
  }
}

public struct Capacity: Codable, Hashable, Sendable {
  public var availableBytes: Int
  public var totalBytes: Int

  public init(availableBytes: Int, totalBytes: Int) {
    self.availableBytes = availableBytes
    self.totalBytes = totalBytes
  }

  enum CodingKeys: String, CodingKey {
    case availableBytes = "available_bytes"
    case totalBytes = "total_bytes"
  }
}

public enum ChangeKind: String, Codable, Hashable, Sendable, CaseIterable {
  case added
  case modified
  case deleted
  case renamed
  case untracked
  case conflicted
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public struct ChangedFile: Codable, Hashable, Sendable {
  public var change: ChangeKind
  public var path: String
  public var staged: Bool

  public init(change: ChangeKind, path: String, staged: Bool) {
    self.change = change
    self.path = path
    self.staged = staged
  }
}

/// Travail pas encore enregistré, tel qu'il le serait : `GET /v1/projects/{id}/changes`.
public struct Changes: Codable, Hashable, Sendable {
  /// `null` si HEAD est détaché.
  public var branch: String?
  public var files: [UnsavedFile]
  /// Commit d'où partent ces modifications. `null` dans un dépôt sans commit.
  public var head: String?
  /// Vrai si la liste des fichiers a été raccourcie.
  public var truncated: Bool
  /// Une fusion ou un déplacement de commits est à finir d'abord, dans le terminal.
  public var unfinished: Bool

  public init(branch: String? = nil, files: [UnsavedFile], head: String? = nil, truncated: Bool, unfinished: Bool) {
    self.branch = branch
    self.files = files
    self.head = head
    self.truncated = truncated
    self.unfinished = unfinished
  }
}

public struct Chat: Codable, Hashable, Sendable {
  /// Sous-agents de la conversation. Toujours complet.
  public var agents: [ChatAgent]
  /// L'outil travaille.
  public var busy: Bool
  public var epoch: String
  /// Vrai si la réponse remplace tout ce que l'app connaissait.
  public var full: Bool
  /// Vrai si des éléments plus anciens existent : `?before=<order>` les donne.
  public var hasEarlier: Bool
  public var items: [ChatItem]
  /// Éléments disparus depuis `since` (texte provisoire, conversation effacée).
  public var removed: [String]
  /// Ce qui attend une réponse, du plus ancien au plus récent. Toujours complet.
  public var requests: [ChatRequest]
  public var revision: Int
  public var state: ChatState

  public init(agents: [ChatAgent], busy: Bool, epoch: String, full: Bool, hasEarlier: Bool, items: [ChatItem], removed: [String], requests: [ChatRequest], revision: Int, state: ChatState) {
    self.agents = agents
    self.busy = busy
    self.epoch = epoch
    self.full = full
    self.hasEarlier = hasEarlier
    self.items = items
    self.removed = removed
    self.requests = requests
    self.revision = revision
    self.state = state
  }

  enum CodingKeys: String, CodingKey {
    case agents
    case busy
    case epoch
    case full
    case hasEarlier = "has_earlier"
    case items
    case removed
    case requests
    case revision
    case state
  }
}

public struct ChatAgent: Codable, Hashable, Sendable, Identifiable {
  /// Dernière action, en quelques mots.
  public var activity: String?
  public var endedAtMs: Int?
  public var id: String
  /// Type de sous-agent, tel que l'outil le nomme.
  public var kind: String?
  public var model: String?
  public var startedAtMs: Int?
  public var state: ToolState
  public var title: String?
  public var tokens: TokenUsage?

  public init(activity: String? = nil, endedAtMs: Int? = nil, id: String, kind: String? = nil, model: String? = nil, startedAtMs: Int? = nil, state: ToolState, title: String? = nil, tokens: TokenUsage? = nil) {
    self.activity = activity
    self.endedAtMs = endedAtMs
    self.id = id
    self.kind = kind
    self.model = model
    self.startedAtMs = startedAtMs
    self.state = state
    self.title = title
    self.tokens = tokens
  }

  enum CodingKeys: String, CodingKey {
    case activity
    case endedAtMs = "ended_at_ms"
    case id
    case kind
    case model
    case startedAtMs = "started_at_ms"
    case state
    case title
    case tokens
  }
}

public struct ChatCommand: Codable, Hashable, Sendable {
  public var argumentHint: String?
  public var description: String?
  /// Sans la barre oblique.
  public var name: String
  /// La commande ouvre un menu dans le terminal, que le chat ne peut pas montrer.
  public var terminal: Bool

  public init(argumentHint: String? = nil, description: String? = nil, name: String, terminal: Bool) {
    self.argumentHint = argumentHint
    self.description = description
    self.name = name
    self.terminal = terminal
  }

  enum CodingKeys: String, CodingKey {
    case argumentHint = "argument_hint"
    case description
    case name
    case terminal
  }
}

public enum ChatContent: Codable, Hashable, Sendable {
  /// Message de l'utilisateur, écrit ici ou dans le terminal.
  case user(User)
  /// Réponse, en Markdown. `streaming` : le texte arrive encore.
  case assistant(AssistantBody)
  /// Raisonnement que l'outil a accepté de montrer.
  case reasoning(Reasoning)
  case tool(ChatTool)
  case notice(Notice)
  /// Forme d'un agent plus récent.
  case unknown

  public struct User: Codable, Hashable, Sendable {
    public var images: Int
    public var text: String

    public init(images: Int, text: String) {
      self.images = images
      self.text = text
    }
  }

  public struct AssistantBody: Codable, Hashable, Sendable {
    public var streaming: Bool
    public var text: String

    public init(streaming: Bool, text: String) {
      self.streaming = streaming
      self.text = text
    }
  }

  public struct Reasoning: Codable, Hashable, Sendable {
    public var text: String

    public init(text: String) {
      self.text = text
    }
  }

  public struct Notice: Codable, Hashable, Sendable {
    public var kind: NoticeKind
    public var text: String?

    public init(kind: NoticeKind, text: String? = nil) {
      self.kind = kind
      self.text = text
    }
  }

  private enum Tag: String, CodingKey { case type }

  public init(from decoder: any Decoder) throws {
    switch try decoder.container(keyedBy: Tag.self).decode(String.self, forKey: .type) {
    case "user": self = .user(try User(from: decoder))
    case "assistant": self = .assistant(try AssistantBody(from: decoder))
    case "reasoning": self = .reasoning(try Reasoning(from: decoder))
    case "tool": self = .tool(try ChatTool(from: decoder))
    case "notice": self = .notice(try Notice(from: decoder))
    default: self = .unknown
    }
  }

  public func encode(to encoder: any Encoder) throws {
    var box = encoder.container(keyedBy: Tag.self)
    switch self {
    case .user(let value):
      try box.encode("user", forKey: .type)
      try value.encode(to: encoder)
    case .assistant(let value):
      try box.encode("assistant", forKey: .type)
      try value.encode(to: encoder)
    case .reasoning(let value):
      try box.encode("reasoning", forKey: .type)
      try value.encode(to: encoder)
    case .tool(let value):
      try box.encode("tool", forKey: .type)
      try value.encode(to: encoder)
    case .notice(let value):
      try box.encode("notice", forKey: .type)
      try value.encode(to: encoder)
    case .unknown: try box.encode("unknown", forKey: .type)
    }
  }
}

public struct ChatItem: Codable, Hashable, Sendable, Identifiable {
  public var atMs: Int?
  public var content: ChatContent
  public var id: String
  /// Position dans le fil, croissante.
  public var order: Int

  public init(atMs: Int? = nil, content: ChatContent, id: String, order: Int) {
    self.atMs = atMs
    self.content = content
    self.id = id
    self.order = order
  }

  enum CodingKeys: String, CodingKey {
    case atMs = "at_ms"
    case content
    case id
    case order
  }
}

public struct ChatQuestion: Codable, Hashable, Sendable, Identifiable {
  /// Une réponse libre est acceptée.
  public var freeText: Bool
  public var header: String?
  public var id: String
  /// Plusieurs réponses possibles.
  public var multiple: Bool
  public var options: [QuestionOption]
  public var question: String
  /// La réponse ne doit pas s'afficher en clair.
  public var secret: Bool

  public init(freeText: Bool, header: String? = nil, id: String, multiple: Bool, options: [QuestionOption], question: String, secret: Bool) {
    self.freeText = freeText
    self.header = header
    self.id = id
    self.multiple = multiple
    self.options = options
    self.question = question
    self.secret = secret
  }

  enum CodingKeys: String, CodingKey {
    case freeText = "free_text"
    case header
    case id
    case multiple
    case options
    case question
    case secret
  }
}

/// Réponse à une demande : `POST /v1/sessions/{id}/chat/requests/{request}`.
///
/// Erreur `request_closed` (409) si elle a déjà reçu une réponse, ici ou dans le terminal.
public enum ChatReply: Codable, Hashable, Sendable {
  /// Choix d'une autorisation ou d'un plan. `message` accompagne un refus.
  case choice(Choice)
  /// Réponses par identifiant de question.
  case answers(Answers)
  /// Écarte les questions sans y répondre.
  case dismiss
  /// Forme d'un agent plus récent.
  case unknown

  public struct Choice: Codable, Hashable, Sendable, Identifiable {
    public var id: String
    public var message: String?

    public init(id: String, message: String? = nil) {
      self.id = id
      self.message = message
    }
  }

  public struct Answers: Codable, Hashable, Sendable {
    public var answers: [String: [String]]

    public init(answers: [String: [String]]) {
      self.answers = answers
    }
  }

  private enum Tag: String, CodingKey { case type }

  public init(from decoder: any Decoder) throws {
    switch try decoder.container(keyedBy: Tag.self).decode(String.self, forKey: .type) {
    case "choice": self = .choice(try Choice(from: decoder))
    case "answers": self = .answers(try Answers(from: decoder))
    case "dismiss": self = .dismiss
    default: self = .unknown
    }
  }

  public func encode(to encoder: any Encoder) throws {
    var box = encoder.container(keyedBy: Tag.self)
    switch self {
    case .choice(let value):
      try box.encode("choice", forKey: .type)
      try value.encode(to: encoder)
    case .answers(let value):
      try box.encode("answers", forKey: .type)
      try value.encode(to: encoder)
    case .dismiss: try box.encode("dismiss", forKey: .type)
    case .unknown: try box.encode("unknown", forKey: .type)
    }
  }
}

public struct ChatRequest: Codable, Hashable, Sendable, Identifiable {
  /// Sous-agent qui demande, si ce n'est pas la conversation principale.
  public var agentId: String?
  public var atMs: Int
  public var content: RequestContent
  public var id: String

  public init(agentId: String? = nil, atMs: Int, content: RequestContent, id: String) {
    self.agentId = agentId
    self.atMs = atMs
    self.content = content
    self.id = id
  }

  enum CodingKeys: String, CodingKey {
    case agentId = "agent_id"
    case atMs = "at_ms"
    case content
    case id
  }
}

public enum ChatState: String, Codable, Hashable, Sendable, CaseIterable {
  case ready
  case starting
  case readOnly = "read_only"
  case toolTooOld = "tool_too_old"
  case closed
  case interrupted
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public struct ChatTask: Codable, Hashable, Sendable {
  public var label: String
  public var state: TaskState

  public init(label: String, state: TaskState) {
    self.label = label
    self.state = state
  }
}

public struct ChatTool: Codable, Hashable, Sendable {
  public var action: ToolAction
  /// Sous-agent lancé par cet appel.
  public var agentId: String?
  /// Questions posées, avec les réponses données.
  public var answers: [GivenAnswer]
  public var durationMs: Int?
  public var files: [FileChange]
  /// Nom donné par l'outil : `Bash`, `mcp__serveur__action`…
  public var name: String
  /// Résultat en texte, coupé.
  public var output: String?
  public var outputTruncated: Bool
  public var state: ToolState
  /// Ce sur quoi il porte : commande, fichier (relatif au dossier de la session), recherche, adresse.
  public var subject: String?
  public var tasks: [ChatTask]
  /// Phrase écrite par le modèle pour décrire l'appel, si elle existe.
  public var title: String?

  public init(action: ToolAction, agentId: String? = nil, answers: [GivenAnswer], durationMs: Int? = nil, files: [FileChange], name: String, output: String? = nil, outputTruncated: Bool, state: ToolState, subject: String? = nil, tasks: [ChatTask], title: String? = nil) {
    self.action = action
    self.agentId = agentId
    self.answers = answers
    self.durationMs = durationMs
    self.files = files
    self.name = name
    self.output = output
    self.outputTruncated = outputTruncated
    self.state = state
    self.subject = subject
    self.tasks = tasks
    self.title = title
  }

  enum CodingKeys: String, CodingKey {
    case action
    case agentId = "agent_id"
    case answers
    case durationMs = "duration_ms"
    case files
    case name
    case output
    case outputTruncated = "output_truncated"
    case state
    case subject
    case tasks
    case title
  }
}

public enum CheckState: String, Codable, Hashable, Sendable, CaseIterable {
  case passed
  case failed
  case running
  case skipped
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public enum ChoiceEffect: String, Codable, Hashable, Sendable, CaseIterable {
  case allowOnce = "allow_once"
  case allowSession = "allow_session"
  case allowAlways = "allow_always"
  case acceptEdits = "accept_edits"
  case deny
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public struct ClaimPairing: Codable, Hashable, Sendable {
  public var code: String
  public var deviceName: String

  public init(code: String, deviceName: String) {
    self.code = code
    self.deviceName = deviceName
  }

  enum CodingKeys: String, CodingKey {
    case code
    case deviceName = "device_name"
  }
}

public enum ClientMessage: Codable, Hashable, Sendable {
  case resize(Resize)
  /// Couleurs du client, transmises aux programmes qui les demandent. Format `#rrggbb`.
  case theme(Theme)
  /// Forme d'un agent plus récent.
  case unknown

  public struct Resize: Codable, Hashable, Sendable {
    public var cols: Int
    public var rows: Int

    public init(cols: Int, rows: Int) {
      self.cols = cols
      self.rows = rows
    }
  }

  public struct Theme: Codable, Hashable, Sendable {
    public var background: String
    public var foreground: String

    public init(background: String, foreground: String) {
      self.background = background
      self.foreground = foreground
    }
  }

  private enum Tag: String, CodingKey { case type }

  public init(from decoder: any Decoder) throws {
    switch try decoder.container(keyedBy: Tag.self).decode(String.self, forKey: .type) {
    case "resize": self = .resize(try Resize(from: decoder))
    case "theme": self = .theme(try Theme(from: decoder))
    default: self = .unknown
    }
  }

  public func encode(to encoder: any Encoder) throws {
    var box = encoder.container(keyedBy: Tag.self)
    switch self {
    case .resize(let value):
      try box.encode("resize", forKey: .type)
      try value.encode(to: encoder)
    case .theme(let value):
      try box.encode("theme", forKey: .type)
      try value.encode(to: encoder)
    case .unknown: try box.encode("unknown", forKey: .type)
    }
  }
}

/// `POST /v1/projects/{id}/commit`.
public struct CommitChanges: Codable, Hashable, Sendable {
  /// Fichiers à enregistrer, en entier. Les autres restent comme ils sont.
  public var files: [ReadFile]
  /// `head` de la relecture.
  public var head: String?
  public var message: String

  public init(files: [ReadFile], head: String? = nil, message: String) {
    self.files = files
    self.head = head
    self.message = message
  }
}

public struct CreateSession: Codable, Hashable, Sendable {
  /// Compte à utiliser pour Claude ou Codex. Par défaut, celui de la CLI.
  public var accountId: String?
  /// Outil à ouvrir, pour le genre `assistant`.
  public var assistant: String?
  public var cols: Int?
  public var copy: NewCopy?
  /// Dossier de départ. Par défaut, le home.
  public var cwd: String?
  public var kind: SessionKind
  /// Nom affiché. Par défaut, celui de l'outil, numéroté s'il est déjà pris dans ce dossier.
  public var name: String?
  public var rows: Int?
  /// Diriger une équipe. Claude et Codex seulement, avec la capacité `team`.
  public var team: Bool

  public init(accountId: String? = nil, assistant: String? = nil, cols: Int? = nil, copy: NewCopy? = nil, cwd: String? = nil, kind: SessionKind, name: String? = nil, rows: Int? = nil, team: Bool = false) {
    self.accountId = accountId
    self.assistant = assistant
    self.cols = cols
    self.copy = copy
    self.cwd = cwd
    self.kind = kind
    self.name = name
    self.rows = rows
    self.team = team
  }

  enum CodingKeys: String, CodingKey {
    case accountId = "account_id"
    case assistant
    case cols
    case copy
    case cwd
    case kind
    case name
    case rows
    case team
  }

  public init(from decoder: any Decoder) throws {
    let box = try decoder.container(keyedBy: CodingKeys.self)
    accountId = try box.decodeIfPresent(String.self, forKey: .accountId)
    assistant = try box.decodeIfPresent(String.self, forKey: .assistant)
    cols = try box.decodeIfPresent(Int.self, forKey: .cols)
    copy = try box.decodeIfPresent(NewCopy.self, forKey: .copy)
    cwd = try box.decodeIfPresent(String.self, forKey: .cwd)
    kind = try box.decode(SessionKind.self, forKey: .kind)
    name = try box.decodeIfPresent(String.self, forKey: .name)
    rows = try box.decodeIfPresent(Int.self, forKey: .rows)
    team = try box.decodeIfPresent(Bool.self, forKey: .team) ?? false
  }
}

/// Jetons d'une journée, au fuseau du VPS.
public struct DailyUsage: Codable, Hashable, Sendable {
  /// `AAAA-MM-JJ`.
  public var date: String
  public var habits: Habits?
  public var tokens: TokenUsage

  public init(date: String, habits: Habits? = nil, tokens: TokenUsage) {
    self.date = date
    self.habits = habits
    self.tokens = tokens
  }
}

/// `GET /v1/digest?day=2026-12-26&timezone=Europe/Paris`.
public struct DayDigest: Codable, Hashable, Sendable {
  /// Consommation de la journée, par compte.
  public var accounts: [DigestAccount]
  public var day: String
  /// Conversations hors d'un projet connu.
  public var elsewhere: [DigestConversation]
  /// Le projet touché en dernier d'abord.
  public var projects: [DigestProject]
  public var routines: [DigestRoutine]

  public init(accounts: [DigestAccount], day: String, elsewhere: [DigestConversation], projects: [DigestProject], routines: [DigestRoutine]) {
    self.accounts = accounts
    self.day = day
    self.elsewhere = elsewhere
    self.projects = projects
    self.routines = routines
  }
}

public struct DetectedAccount: Codable, Hashable, Sendable {
  public var configDir: String
  public var label: String
  public var tool: ToolId

  public init(configDir: String, label: String, tool: ToolId) {
    self.configDir = configDir
    self.label = label
    self.tool = tool
  }

  enum CodingKeys: String, CodingKey {
    case configDir = "config_dir"
    case label
    case tool
  }
}

/// Appareil autorisé à parler à l'agent.
public struct Device: Codable, Hashable, Sendable, Identifiable {
  public var createdAtMs: Int
  /// Vrai pour l'appareil qui fait la requête.
  public var current: Bool
  public var id: String
  public var lastSeenMs: Int?
  public var name: String

  public init(createdAtMs: Int, current: Bool, id: String, lastSeenMs: Int? = nil, name: String) {
    self.createdAtMs = createdAtMs
    self.current = current
    self.id = id
    self.lastSeenMs = lastSeenMs
    self.name = name
  }

  enum CodingKeys: String, CodingKey {
    case createdAtMs = "created_at_ms"
    case current
    case id
    case lastSeenMs = "last_seen_ms"
    case name
  }
}

public struct DeviceCredentials: Codable, Hashable, Sendable {
  public var deviceId: String
  /// Remis une seule fois : l'agent n'en conserve que l'empreinte.
  public var token: String

  public init(deviceId: String, token: String) {
    self.deviceId = deviceId
    self.token = token
  }

  enum CodingKeys: String, CodingKey {
    case deviceId = "device_id"
    case token
  }
}

public struct DigestAccount: Codable, Hashable, Sendable {
  public var accountId: String
  public var usage: TokenUsage

  public init(accountId: String, usage: TokenUsage) {
    self.accountId = accountId
    self.usage = usage
  }

  enum CodingKeys: String, CodingKey {
    case accountId = "account_id"
    case usage
  }
}

/// Une conversation où quelque chose s'est passé dans la journée.
public struct DigestConversation: Codable, Hashable, Sendable {
  public var accountId: String?
  /// Début de la dernière réponse.
  public var answered: String?
  /// Début de la dernière demande.
  public var asked: String?
  public var conversationId: String
  public var kind: SessionKind
  public var lastAtMs: Int?
  public var name: String?
  /// Demandes de l'utilisateur ce jour-là.
  public var requests: Int
  public var sessionId: String?
  public var state: DigestState

  public init(accountId: String? = nil, answered: String? = nil, asked: String? = nil, conversationId: String, kind: SessionKind, lastAtMs: Int? = nil, name: String? = nil, requests: Int, sessionId: String? = nil, state: DigestState) {
    self.accountId = accountId
    self.answered = answered
    self.asked = asked
    self.conversationId = conversationId
    self.kind = kind
    self.lastAtMs = lastAtMs
    self.name = name
    self.requests = requests
    self.sessionId = sessionId
    self.state = state
  }

  enum CodingKeys: String, CodingKey {
    case accountId = "account_id"
    case answered
    case asked
    case conversationId = "conversation_id"
    case kind
    case lastAtMs = "last_at_ms"
    case name
    case requests
    case sessionId = "session_id"
    case state
  }
}

public struct DigestProject: Codable, Hashable, Sendable {
  /// Commits de la journée, toutes branches locales et copies confondues.
  public var commits: [GitCommit]
  public var commitsTotal: Int
  public var conversations: [DigestConversation]
  public var name: String
  public var path: String

  public init(commits: [GitCommit], commitsTotal: Int, conversations: [DigestConversation], name: String, path: String) {
    self.commits = commits
    self.commitsTotal = commitsTotal
    self.conversations = conversations
    self.name = name
    self.path = path
  }

  enum CodingKeys: String, CodingKey {
    case commits
    case commitsTotal = "commits_total"
    case conversations
    case name
    case path
  }
}

public struct DigestRoutine: Codable, Hashable, Sendable {
  public var name: String
  public var routineId: String
  public var run: RoutineRun

  public init(name: String, routineId: String, run: RoutineRun) {
    self.name = name
    self.routineId = routineId
    self.run = run
  }

  enum CodingKeys: String, CodingKey {
    case name
    case routineId = "routine_id"
    case run
  }
}

public enum DigestState: String, Codable, Hashable, Sendable, CaseIterable {
  case working
  case waiting
  case limited
  case done
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

/// Corps de toute réponse d'erreur.
public struct ErrorBody: Codable, Hashable, Sendable {
  public var error: ErrorDetail

  public init(error: ErrorDetail) {
    self.error = error
  }
}

public struct ErrorDetail: Codable, Hashable, Sendable {
  /// Code stable, destiné au programme (`session_not_found`).
  public var code: String
  /// Explication technique en anglais. Le texte montré à l'utilisateur est écrit dans l'app.
  public var message: String

  public init(code: String, message: String) {
    self.code = code
    self.message = message
  }
}

public struct FileChange: Codable, Hashable, Sendable {
  public var added: Int
  /// Morceaux au format unifié (`@@ … @@`, puis ` `, `+`, `-`), sans en-tête de fichier.
  public var patch: String
  /// Relatif au dossier de la session quand le fichier s'y trouve.
  public var path: String
  public var removed: Int
  public var truncated: Bool

  public init(added: Int, patch: String, path: String, removed: Int, truncated: Bool) {
    self.added = added
    self.patch = patch
    self.path = path
    self.removed = removed
    self.truncated = truncated
  }
}

/// Une conversation qui contient les mots cherchés.
public struct FoundConversation: Codable, Hashable, Sendable {
  public var accountId: String?
  public var conversationId: String
  public var folder: String?
  /// Les premières phrases trouvées, les plus récentes d'abord.
  public var hits: [SearchHit]
  public var hitsTotal: Int
  /// Claude ou Codex.
  public var kind: SessionKind
  public var lastAtMs: Int?
  /// Nom de la session, à défaut le début de la première demande.
  public var name: String?
  public var projectPath: String?
  /// Session ouverte sur cette conversation. Sinon, `POST /v1/conversations/open` la rouvre.
  public var sessionId: String?

  public init(accountId: String? = nil, conversationId: String, folder: String? = nil, hits: [SearchHit], hitsTotal: Int, kind: SessionKind, lastAtMs: Int? = nil, name: String? = nil, projectPath: String? = nil, sessionId: String? = nil) {
    self.accountId = accountId
    self.conversationId = conversationId
    self.folder = folder
    self.hits = hits
    self.hitsTotal = hitsTotal
    self.kind = kind
    self.lastAtMs = lastAtMs
    self.name = name
    self.projectPath = projectPath
    self.sessionId = sessionId
  }

  enum CodingKeys: String, CodingKey {
    case accountId = "account_id"
    case conversationId = "conversation_id"
    case folder
    case hits
    case hitsTotal = "hits_total"
    case kind
    case lastAtMs = "last_at_ms"
    case name
    case projectPath = "project_path"
    case sessionId = "session_id"
  }
}

public struct GitCommit: Codable, Hashable, Sendable {
  public var author: String
  public var committedAtMs: Int
  public var hash: String
  public var shortHash: String
  public var subject: String

  public init(author: String, committedAtMs: Int, hash: String, shortHash: String, subject: String) {
    self.author = author
    self.committedAtMs = committedAtMs
    self.hash = hash
    self.shortHash = shortHash
    self.subject = subject
  }

  enum CodingKeys: String, CodingKey {
    case author
    case committedAtMs = "committed_at_ms"
    case hash
    case shortHash = "short_hash"
    case subject
  }
}

public struct GitSummary: Codable, Hashable, Sendable {
  public var ahead: Int?
  public var behind: Int?
  /// `null` si HEAD est détaché.
  public var branch: String?
  public var conflicted: Int
  /// Commit courant, abrégé. `null` dans un dépôt sans commit.
  public var head: String?
  public var lastCommit: GitCommit?
  public var modified: Int
  public var staged: Int
  public var untracked: Int
  public var upstream: String?

  public init(ahead: Int? = nil, behind: Int? = nil, branch: String? = nil, conflicted: Int, head: String? = nil, lastCommit: GitCommit? = nil, modified: Int, staged: Int, untracked: Int, upstream: String? = nil) {
    self.ahead = ahead
    self.behind = behind
    self.branch = branch
    self.conflicted = conflicted
    self.head = head
    self.lastCommit = lastCommit
    self.modified = modified
    self.staged = staged
    self.untracked = untracked
    self.upstream = upstream
  }

  enum CodingKeys: String, CodingKey {
    case ahead
    case behind
    case branch
    case conflicted
    case head
    case lastCommit = "last_commit"
    case modified
    case staged
    case untracked
    case upstream
  }
}

public struct GivenAnswer: Codable, Hashable, Sendable {
  /// Vide si la question a été écartée.
  public var answers: [String]
  public var question: String

  public init(answers: [String], question: String) {
    self.answers = answers
    self.question = question
  }
}

/// Historique de plusieurs branches à la fois, de quoi les dessiner.
public struct Graph: Codable, Hashable, Sendable {
  /// Du plus récent au plus ancien, un commit toujours avant ses parents.
  public var commits: [GraphCommit]
  /// Commit sur lequel se trouve le dossier du projet.
  public var head: String?
  /// Branches locales dont le dernier commit est trop ancien pour figurer ici.
  public var others: Int

  public init(commits: [GraphCommit], head: String? = nil, others: Int) {
    self.commits = commits
    self.head = head
    self.others = others
  }
}

public struct GraphCommit: Codable, Hashable, Sendable {
  public var commit: GitCommit
  /// Identifiants complets, le premier est la branche suivie. Un parent absent de la liste est plus
  /// ancien que ce qu'elle montre.
  public var parents: [String]
  /// Branches qui en sont là.
  public var refs: [GraphRef]

  public init(commit: GitCommit, parents: [String], refs: [GraphRef]) {
    self.commit = commit
    self.parents = parents
    self.refs = refs
  }
}

public struct GraphRef: Codable, Hashable, Sendable {
  public var current: Bool
  /// Branche par défaut du dépôt.
  public var main: Bool
  public var name: String
  public var remote: Bool
  /// Ouverte dans un autre dossier de travail, souvent par un agent.
  public var worktree: Bool

  public init(current: Bool, main: Bool, name: String, remote: Bool, worktree: Bool) {
    self.current = current
    self.main = main
    self.name = name
    self.remote = remote
    self.worktree = worktree
  }
}

/// Façon dont les conversations se relisent en une journée, sous-agents exclus.
///
/// À chaque réponse, le modèle relit toute la conversation. Le cache rend cette relecture bien moins
/// chère, sauf après une pause trop longue ou un changement de modèle.
public struct Habits: Codable, Hashable, Sendable {
  /// Tokens relus sans cache à cause d'elles.
  public var coldResumeTokens: Int
  /// Reprises après une pause plus longue que la durée du cache.
  public var coldResumes: Int
  /// Somme des tokens relus ou lus pour ces réponses. Divisée par `replies` : taille moyenne.
  public var contextTokens: Int
  public var modelSwitchTokens: Int
  public var modelSwitches: Int
  public var replies: Int

  public init(coldResumeTokens: Int = 0, coldResumes: Int = 0, contextTokens: Int = 0, modelSwitchTokens: Int = 0, modelSwitches: Int = 0, replies: Int = 0) {
    self.coldResumeTokens = coldResumeTokens
    self.coldResumes = coldResumes
    self.contextTokens = contextTokens
    self.modelSwitchTokens = modelSwitchTokens
    self.modelSwitches = modelSwitches
    self.replies = replies
  }

  enum CodingKeys: String, CodingKey {
    case coldResumeTokens = "cold_resume_tokens"
    case coldResumes = "cold_resumes"
    case contextTokens = "context_tokens"
    case modelSwitchTokens = "model_switch_tokens"
    case modelSwitches = "model_switches"
    case replies
  }

  public init(from decoder: any Decoder) throws {
    let box = try decoder.container(keyedBy: CodingKeys.self)
    coldResumeTokens = try box.decodeIfPresent(Int.self, forKey: .coldResumeTokens) ?? 0
    coldResumes = try box.decodeIfPresent(Int.self, forKey: .coldResumes) ?? 0
    contextTokens = try box.decodeIfPresent(Int.self, forKey: .contextTokens) ?? 0
    modelSwitchTokens = try box.decodeIfPresent(Int.self, forKey: .modelSwitchTokens) ?? 0
    modelSwitches = try box.decodeIfPresent(Int.self, forKey: .modelSwitches) ?? 0
    replies = try box.decodeIfPresent(Int.self, forKey: .replies) ?? 0
  }
}

public struct Health: Codable, Hashable, Sendable {
  public var api: String
  /// Empreinte courte du binaire en cours d'exécution.
  public var buildId: String
  /// Fonctions prises en charge, pour qu'une app récente s'adapte à un agent ancien.
  public var capabilities: [String]
  /// `null` tant qu'un premier intervalle de mesure n'est pas écoulé.
  public var cpuPercent: Double?
  public var disk: Capacity?
  public var host: HostInfo
  /// Adresses sur lesquelles l'agent écoute réellement.
  public var listening: [String]
  public var loadAverage: [Double]?
  public var memory: Capacity?
  public var service: ServiceInfo
  public var startedAtMs: Int
  public var tmux: TmuxInfo
  public var uptimeS: Int
  public var version: String

  public init(api: String, buildId: String, capabilities: [String], cpuPercent: Double? = nil, disk: Capacity? = nil, host: HostInfo, listening: [String], loadAverage: [Double]? = nil, memory: Capacity? = nil, service: ServiceInfo, startedAtMs: Int, tmux: TmuxInfo, uptimeS: Int, version: String) {
    self.api = api
    self.buildId = buildId
    self.capabilities = capabilities
    self.cpuPercent = cpuPercent
    self.disk = disk
    self.host = host
    self.listening = listening
    self.loadAverage = loadAverage
    self.memory = memory
    self.service = service
    self.startedAtMs = startedAtMs
    self.tmux = tmux
    self.uptimeS = uptimeS
    self.version = version
  }

  enum CodingKeys: String, CodingKey {
    case api
    case buildId = "build_id"
    case capabilities
    case cpuPercent = "cpu_percent"
    case disk
    case host
    case listening
    case loadAverage = "load_average"
    case memory
    case service
    case startedAtMs = "started_at_ms"
    case tmux
    case uptimeS = "uptime_s"
    case version
  }
}

public struct HostInfo: Codable, Hashable, Sendable {
  public var arch: String
  public var cpus: Int
  public var hostname: String
  public var kernel: String
  public var os: String
  public var uptimeS: Int?

  public init(arch: String, cpus: Int, hostname: String, kernel: String, os: String, uptimeS: Int? = nil) {
    self.arch = arch
    self.cpus = cpus
    self.hostname = hostname
    self.kernel = kernel
    self.os = os
    self.uptimeS = uptimeS
  }

  enum CodingKeys: String, CodingKey {
    case arch
    case cpus
    case hostname
    case kernel
    case os
    case uptimeS = "uptime_s"
  }
}

public enum InstallMethod: String, Codable, Hashable, Sendable, CaseIterable {
  case native
  case npm
  case other
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

/// `GET /v1/projects/{id}/issues/{number}`.
public struct IssueDetail: Codable, Hashable, Sendable {
  public var assignees: [String]
  public var author: String?
  public var comments: Int?
  public var createdAtMs: Int?
  public var labels: [IssueLabel]
  /// Confié au compte connecté.
  public var mine: Bool
  public var number: Int
  /// Pull requests ouvertes qui le fermeraient.
  public var pulls: [Int]
  /// Session que Relay a ouverte pour lui, tant qu'elle existe.
  public var sessionId: String?
  public var title: String
  public var updatedAtMs: Int?
  public var url: String
  public var body: String
  public var commentsList: [PullComment]
  /// Des commentaires plus anciens manquent.
  public var discussionTruncated: Bool
  public var open: Bool
  public var repository: String

  public init(assignees: [String], author: String? = nil, comments: Int? = nil, createdAtMs: Int? = nil, labels: [IssueLabel], mine: Bool, number: Int, pulls: [Int], sessionId: String? = nil, title: String, updatedAtMs: Int? = nil, url: String, body: String, commentsList: [PullComment], discussionTruncated: Bool, open: Bool, repository: String) {
    self.assignees = assignees
    self.author = author
    self.comments = comments
    self.createdAtMs = createdAtMs
    self.labels = labels
    self.mine = mine
    self.number = number
    self.pulls = pulls
    self.sessionId = sessionId
    self.title = title
    self.updatedAtMs = updatedAtMs
    self.url = url
    self.body = body
    self.commentsList = commentsList
    self.discussionTruncated = discussionTruncated
    self.open = open
    self.repository = repository
  }

  enum CodingKeys: String, CodingKey {
    case assignees
    case author
    case comments
    case createdAtMs = "created_at_ms"
    case labels
    case mine
    case number
    case pulls
    case sessionId = "session_id"
    case title
    case updatedAtMs = "updated_at_ms"
    case url
    case body
    case commentsList = "comments_list"
    case discussionTruncated = "discussion_truncated"
    case open
    case repository
  }
}

public struct IssueLabel: Codable, Hashable, Sendable {
  /// Six chiffres hexadécimaux, sans dièse.
  public var color: String
  public var name: String

  public init(color: String, name: String) {
    self.color = color
    self.name = name
  }
}

public struct IssueRepository: Codable, Hashable, Sendable {
  /// Tickets ouverts, le dernier modifié d'abord.
  public var issues: [Ticket]
  /// `proprietaire/depot`.
  public var name: String
  /// Nombre total de tickets ouverts : `issues` peut en montrer moins.
  public var open: Int?
  /// Projets du serveur dont c'est le dépôt distant, au moins un.
  public var projects: [String]
  /// Faux si GitHub n'a pas montré ce dépôt à ce compte, ou si ses tickets sont fermés.
  public var readable: Bool

  public init(issues: [Ticket], name: String, open: Int? = nil, projects: [String], readable: Bool) {
    self.issues = issues
    self.name = name
    self.open = open
    self.projects = projects
    self.readable = readable
  }
}

/// `GET /v1/issues`.
public struct Issues: Codable, Hashable, Sendable {
  public var access: PullAccess
  public var me: String?
  public var readAtMs: Int
  public var repositories: [IssueRepository]

  public init(access: PullAccess, me: String? = nil, readAtMs: Int, repositories: [IssueRepository]) {
    self.access = access
    self.me = me
    self.readAtMs = readAtMs
    self.repositories = repositories
  }

  enum CodingKeys: String, CodingKey {
    case access
    case me
    case readAtMs = "read_at_ms"
    case repositories
  }
}

/// Opération longue, suivie par `/v1/events` ou `/v1/jobs/{id}`.
public struct Job: Codable, Hashable, Sendable, Identifiable {
  /// Commande exécutée, telle qu'affichée à l'utilisateur.
  public var command: String
  public var exitCode: Int?
  public var finishedAtMs: Int?
  public var id: String
  /// Nature de l'opération (`tool_install`, `tool_update`, `project_clone`).
  public var kind: String
  /// Fin de la sortie de la commande.
  public var output: String
  public var startedAtMs: Int
  public var state: JobState
  /// Objet de l'opération, par exemple `claude`.
  public var subject: String

  public init(command: String, exitCode: Int? = nil, finishedAtMs: Int? = nil, id: String, kind: String, output: String, startedAtMs: Int, state: JobState, subject: String) {
    self.command = command
    self.exitCode = exitCode
    self.finishedAtMs = finishedAtMs
    self.id = id
    self.kind = kind
    self.output = output
    self.startedAtMs = startedAtMs
    self.state = state
    self.subject = subject
  }

  enum CodingKeys: String, CodingKey {
    case command
    case exitCode = "exit_code"
    case finishedAtMs = "finished_at_ms"
    case id
    case kind
    case output
    case startedAtMs = "started_at_ms"
    case state
    case subject
  }
}

public enum JobState: String, Codable, Hashable, Sendable, CaseIterable {
  case running
  case succeeded
  case failed
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public struct Live: Codable, Hashable, Sendable {
  public var ask: LiveAsk?
  public var atMs: Int
  /// Les plus pressantes d'abord. Les sessions au repos n'y figurent pas.
  public var lines: [LiveLine]
  /// Sessions actives qui n'ont pas tenu dans `lines`.
  public var more: Int
  /// Nom du serveur, tel qu'il se nomme lui-même.
  public var server: String
  public var waiting: Int
  public var working: Int

  public init(ask: LiveAsk? = nil, atMs: Int, lines: [LiveLine], more: Int, server: String, waiting: Int, working: Int) {
    self.ask = ask
    self.atMs = atMs
    self.lines = lines
    self.more = more
    self.server = server
    self.waiting = waiting
    self.working = working
  }

  enum CodingKeys: String, CodingKey {
    case ask
    case atMs = "at_ms"
    case lines
    case more
    case server
    case waiting
    case working
  }
}

public struct LiveAsk: Codable, Hashable, Sendable {
  public var atMs: Int
  public var content: LiveAskContent
  /// Autres demandes en attente, toutes sessions confondues.
  public var others: Int
  /// À renvoyer à `POST /v1/sessions/{session}/chat/requests/{request}`.
  public var request: String
  public var session: String

  public init(atMs: Int, content: LiveAskContent, others: Int, request: String, session: String) {
    self.atMs = atMs
    self.content = content
    self.others = others
    self.request = request
    self.session = session
  }

  enum CodingKeys: String, CodingKey {
    case atMs = "at_ms"
    case content
    case others
    case request
    case session
  }
}

/// Une demande raccourcie. `partial` : le texte a été coupé, ou la réponse demande l'app.
public enum LiveAskContent: Codable, Hashable, Sendable {
  case approval(Approval)
  case question(Question)
  case folder(Folder)
  case plan(Plan)
  /// Forme d'un agent plus récent.
  case unknown

  public struct Approval: Codable, Hashable, Sendable {
    public var action: ToolAction
    /// Lignes ajoutées et retirées, quand la demande porte sur des fichiers.
    public var added: Int?
    public var choices: [ApprovalChoice]
    public var partial: Bool
    public var removed: Int?
    /// Commande, fichier ou adresse.
    public var subject: String?
    public var title: String?
    /// Nom donné par l'outil : `Bash`, `Edit`…
    public var tool: String

    public init(action: ToolAction, added: Int? = nil, choices: [ApprovalChoice], partial: Bool, removed: Int? = nil, subject: String? = nil, title: String? = nil, tool: String) {
      self.action = action
      self.added = added
      self.choices = choices
      self.partial = partial
      self.removed = removed
      self.subject = subject
      self.title = title
      self.tool = tool
    }
  }

  public struct Question: Codable, Hashable, Sendable, Identifiable {
    /// Identifiant de la question, clé de la réponse.
    public var id: String
    public var options: [String]
    /// Plusieurs questions, plusieurs réponses ou réponse secrète : à régler dans l'app.
    public var partial: Bool
    public var text: String

    public init(id: String, options: [String], partial: Bool, text: String) {
      self.id = id
      self.options = options
      self.partial = partial
      self.text = text
    }
  }

  public struct Folder: Codable, Hashable, Sendable {
    public var choices: [ApprovalChoice]
    public var path: String

    public init(choices: [ApprovalChoice], path: String) {
      self.choices = choices
      self.path = path
    }
  }

  public struct Plan: Codable, Hashable, Sendable {
    public var choices: [ApprovalChoice]
    public var excerpt: String
    public var partial: Bool

    public init(choices: [ApprovalChoice], excerpt: String, partial: Bool) {
      self.choices = choices
      self.excerpt = excerpt
      self.partial = partial
    }
  }

  private enum Tag: String, CodingKey { case type }

  public init(from decoder: any Decoder) throws {
    switch try decoder.container(keyedBy: Tag.self).decode(String.self, forKey: .type) {
    case "approval": self = .approval(try Approval(from: decoder))
    case "question": self = .question(try Question(from: decoder))
    case "folder": self = .folder(try Folder(from: decoder))
    case "plan": self = .plan(try Plan(from: decoder))
    default: self = .unknown
    }
  }

  public func encode(to encoder: any Encoder) throws {
    var box = encoder.container(keyedBy: Tag.self)
    switch self {
    case .approval(let value):
      try box.encode("approval", forKey: .type)
      try value.encode(to: encoder)
    case .question(let value):
      try box.encode("question", forKey: .type)
      try value.encode(to: encoder)
    case .folder(let value):
      try box.encode("folder", forKey: .type)
      try value.encode(to: encoder)
    case .plan(let value):
      try box.encode("plan", forKey: .type)
      try value.encode(to: encoder)
    case .unknown: try box.encode("unknown", forKey: .type)
    }
  }
}

public struct LiveLine: Codable, Hashable, Sendable {
  /// Sous-agents au travail.
  public var agents: Int
  public var assistant: String?
  /// Nom du dossier de travail.
  public var folder: String?
  public var kind: SessionKind
  public var mood: LiveMood
  public var name: String
  public var session: String
  /// Depuis quand elle est dans cet état.
  public var sinceMs: Int
  public var step: LiveStep?
  public var tasks: LiveTasks?
  /// Durée du travail qui vient de finir.
  public var workedMs: Int?

  public init(agents: Int, assistant: String? = nil, folder: String? = nil, kind: SessionKind, mood: LiveMood, name: String, session: String, sinceMs: Int, step: LiveStep? = nil, tasks: LiveTasks? = nil, workedMs: Int? = nil) {
    self.agents = agents
    self.assistant = assistant
    self.folder = folder
    self.kind = kind
    self.mood = mood
    self.name = name
    self.session = session
    self.sinceMs = sinceMs
    self.step = step
    self.tasks = tasks
    self.workedMs = workedMs
  }

  enum CodingKeys: String, CodingKey {
    case agents
    case assistant
    case folder
    case kind
    case mood
    case name
    case session
    case sinceMs = "since_ms"
    case step
    case tasks
    case workedMs = "worked_ms"
  }
}

/// Du moins pressant au plus pressant.
public enum LiveMood: String, Codable, Hashable, Sendable, CaseIterable {
  case done
  case limited
  case working
  case asking
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

/// Dernière action de l'outil.
public struct LiveStep: Codable, Hashable, Sendable {
  public var action: ToolAction
  /// Phrase du modèle, sinon ce sur quoi porte l'action. Coupé.
  public var text: String?

  public init(action: ToolAction, text: String? = nil) {
    self.action = action
    self.text = text
  }
}

/// Avancement annoncé par l'outil dans sa propre liste de tâches. Jamais estimé.
public struct LiveTasks: Codable, Hashable, Sendable {
  /// Tâche en cours.
  public var current: String?
  public var done: Int
  public var total: Int

  public init(current: String? = nil, done: Int, total: Int) {
    self.current = current
    self.done = done
    self.total = total
  }
}

public enum LoginState: String, Codable, Hashable, Sendable, CaseIterable {
  case loggedIn = "logged_in"
  case loggedOut = "logged_out"
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public enum MergeMethod: String, Codable, Hashable, Sendable, CaseIterable {
  case merge
  case squash
  case rebase
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public struct MergePull: Codable, Hashable, Sendable {
  /// Commit lu : GitHub refuse la fusion si un autre a été poussé depuis.
  public var head: String
  public var method: MergeMethod

  public init(head: String, method: MergeMethod) {
    self.head = head
    self.method = method
  }
}

/// Ce que GitHub répondrait à une demande de fusion.
public enum MergeReadiness: String, Codable, Hashable, Sendable, CaseIterable {
  case ready
  case unstable
  case blocked
  case behind
  case conflict
  case draft
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

/// État relu sur GitHub après une demande de fusion.
public struct Merged: Codable, Hashable, Sendable {
  /// Acceptée, mais pas encore faite.
  public var pending: Bool
  public var state: PullState

  public init(pending: Bool, state: PullState) {
    self.pending = pending
    self.state = state
  }
}

/// Copie de travail : un worktree Git, sur sa propre branche, à partir du dernier commit.
public struct NewCopy: Codable, Hashable, Sendable {
  /// Écrit librement, l'agent en fait un nom de branche. Une branche de ce nom est reprise si elle
  /// existe. Par défaut, `relay-1`, `relay-2` et ainsi de suite.
  public var name: String?

  public init(name: String? = nil) {
    self.name = name
  }
}

public enum NoticeKind: String, Codable, Hashable, Sendable, CaseIterable {
  case command
  case output
  case compacted
  case interrupted
  case error
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

/// Rouvre une conversation passée dans une nouvelle session : `POST /v1/conversations/open`.
public struct OpenConversation: Codable, Hashable, Sendable {
  public var accountId: String?
  public var conversationId: String
  public var kind: SessionKind

  public init(accountId: String? = nil, conversationId: String, kind: SessionKind) {
    self.accountId = accountId
    self.conversationId = conversationId
    self.kind = kind
  }

  enum CodingKeys: String, CodingKey {
    case accountId = "account_id"
    case conversationId = "conversation_id"
    case kind
  }
}

/// Ce que changerait un retour : `GET /v1/sessions/{id}/points/{point}`.
public struct PointDetail: Codable, Hashable, Sendable, Identifiable {
  public var atMs: Int
  public var id: String
  public var kind: PointKind
  /// Début de la demande qui a suivi.
  public var text: String?
  /// Commits faits depuis. Ils restent dans l'historique.
  public var commitsSince: Int?
  /// De l'état présent vers celui du point : une ligne ajoutée depuis y est retirée.
  public var files: [FileChange]
  public var filesTotal: Int
  /// Autres sessions ouvertes dans le même dossier, dont le travail serait touché.
  public var sharedWith: [String]
  /// Fichiers trop lourds pour être gardés : ils resteront tels quels.
  public var skipped: [String]

  public init(atMs: Int, id: String, kind: PointKind, text: String? = nil, commitsSince: Int? = nil, files: [FileChange], filesTotal: Int, sharedWith: [String], skipped: [String]) {
    self.atMs = atMs
    self.id = id
    self.kind = kind
    self.text = text
    self.commitsSince = commitsSince
    self.files = files
    self.filesTotal = filesTotal
    self.sharedWith = sharedWith
    self.skipped = skipped
  }

  enum CodingKeys: String, CodingKey {
    case atMs = "at_ms"
    case id
    case kind
    case text
    case commitsSince = "commits_since"
    case files
    case filesTotal = "files_total"
    case sharedWith = "shared_with"
    case skipped
  }
}

public enum PointKind: String, Codable, Hashable, Sendable, CaseIterable {
  case request
  case restore
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

/// `GET /v1/sessions/{id}/points`.
public struct Points: Codable, Hashable, Sendable {
  public var access: PointsAccess
  /// Le plus récent d'abord.
  public var items: [RestorePoint]

  public init(access: PointsAccess, items: [RestorePoint]) {
    self.access = access
    self.items = items
  }
}

/// Ce qui empêche de garder des points.
public enum PointsAccess: String, Codable, Hashable, Sendable, CaseIterable {
  case ready
  case noRepository = "no_repository"
  case tooLarge = "too_large"
  case unsupported
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public struct Project: Codable, Hashable, Sendable, Identifiable {
  public var git: GitSummary?
  /// Identifiant stable, dérivé du chemin.
  public var id: String
  public var name: String
  public var path: String

  public init(git: GitSummary? = nil, id: String, name: String, path: String) {
    self.git = git
    self.id = id
    self.name = name
    self.path = path
  }
}

public struct ProjectDetail: Codable, Hashable, Sendable, Identifiable {
  public var git: GitSummary?
  /// Identifiant stable, dérivé du chemin.
  public var id: String
  public var name: String
  public var path: String
  public var files: [ChangedFile]
  /// Vrai si la liste des fichiers a été raccourcie.
  public var filesTruncated: Bool
  /// Adresse du dépôt distant, sans identifiants.
  public var remoteUrl: String?
  public var worktrees: [Worktree]

  public init(git: GitSummary? = nil, id: String, name: String, path: String, files: [ChangedFile], filesTruncated: Bool, remoteUrl: String? = nil, worktrees: [Worktree]) {
    self.git = git
    self.id = id
    self.name = name
    self.path = path
    self.files = files
    self.filesTruncated = filesTruncated
    self.remoteUrl = remoteUrl
    self.worktrees = worktrees
  }

  enum CodingKeys: String, CodingKey {
    case git
    case id
    case name
    case path
    case files
    case filesTruncated = "files_truncated"
    case remoteUrl = "remote_url"
    case worktrees
  }
}

/// Consommation du travail fait dans un projet, tous comptes confondus.
public struct ProjectUsage: Codable, Hashable, Sendable {
  public var daily: [DailyUsage]
  public var lastUsedAtMs: Int?
  public var name: String?
  /// `null` pour ce qui s'est passé hors des projets connus.
  public var projectId: String?
  public var tokens: TokenUsage
  public var tools: [ToolUsage]

  public init(daily: [DailyUsage], lastUsedAtMs: Int? = nil, name: String? = nil, projectId: String? = nil, tokens: TokenUsage, tools: [ToolUsage]) {
    self.daily = daily
    self.lastUsedAtMs = lastUsedAtMs
    self.name = name
    self.projectId = projectId
    self.tokens = tokens
    self.tools = tools
  }

  enum CodingKeys: String, CodingKey {
    case daily
    case lastUsedAtMs = "last_used_at_ms"
    case name
    case projectId = "project_id"
    case tokens
    case tools
  }
}

/// `POST /v1/prompts` et `PUT /v1/prompts/{id}`.
public struct PromptSettings: Codable, Hashable, Sendable {
  public var name: String
  /// Projet où la proposer. Partout, s'il est absent.
  public var projectPath: String?
  public var text: String

  public init(name: String, projectPath: String? = nil, text: String) {
    self.name = name
    self.projectPath = projectPath
    self.text = text
  }

  enum CodingKeys: String, CodingKey {
    case name
    case projectPath = "project_path"
    case text
  }
}

public struct Pull: Codable, Hashable, Sendable {
  public var added: Int
  /// Une relecture est demandée au compte connecté, ou à une de ses équipes.
  public var asked: Bool
  /// `null` si le compte n'existe plus.
  public var author: String?
  public var base: String
  /// Branche proposée, et celle qui la recevrait.
  public var branch: String
  public var changedFiles: Int
  public var checks: CheckState?
  public var comments: Int?
  /// `null` tant que GitHub ne l'a pas calculé.
  public var conflict: Bool?
  public var createdAtMs: Int?
  public var decision: PullDecision?
  public var draft: Bool
  /// Commit proposé, à redonner pour relire ou fusionner : c'est celui-là qui a été lu.
  public var head: String
  /// Ouverte par le compte connecté.
  public var mine: Bool
  public var number: Int
  public var removed: Int
  /// Le compte connecté a déjà relu ce dernier commit.
  public var reviewed: Bool
  public var state: PullState
  public var title: String
  public var updatedAtMs: Int?
  public var url: String

  public init(added: Int, asked: Bool, author: String? = nil, base: String, branch: String, changedFiles: Int, checks: CheckState? = nil, comments: Int? = nil, conflict: Bool? = nil, createdAtMs: Int? = nil, decision: PullDecision? = nil, draft: Bool, head: String, mine: Bool, number: Int, removed: Int, reviewed: Bool, state: PullState, title: String, updatedAtMs: Int? = nil, url: String) {
    self.added = added
    self.asked = asked
    self.author = author
    self.base = base
    self.branch = branch
    self.changedFiles = changedFiles
    self.checks = checks
    self.comments = comments
    self.conflict = conflict
    self.createdAtMs = createdAtMs
    self.decision = decision
    self.draft = draft
    self.head = head
    self.mine = mine
    self.number = number
    self.removed = removed
    self.reviewed = reviewed
    self.state = state
    self.title = title
    self.updatedAtMs = updatedAtMs
    self.url = url
  }

  enum CodingKeys: String, CodingKey {
    case added
    case asked
    case author
    case base
    case branch
    case changedFiles = "changed_files"
    case checks
    case comments
    case conflict
    case createdAtMs = "created_at_ms"
    case decision
    case draft
    case head
    case mine
    case number
    case removed
    case reviewed
    case state
    case title
    case updatedAtMs = "updated_at_ms"
    case url
  }
}

/// Ce qui permet, ou empêche, de lire GitHub.
public enum PullAccess: String, Codable, Hashable, Sendable, CaseIterable {
  case ready
  case toolMissing = "tool_missing"
  case signedOut = "signed_out"
  case noRepository = "no_repository"
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public struct PullCheck: Codable, Hashable, Sendable {
  public var name: String
  /// Le dépôt l'exige avant de fusionner.
  public var required: Bool
  public var state: CheckState
  public var url: String?

  public init(name: String, required: Bool, state: CheckState, url: String? = nil) {
    self.name = name
    self.required = required
    self.state = state
    self.url = url
  }
}

public struct PullComment: Codable, Hashable, Sendable {
  public var atMs: Int?
  public var author: String?
  public var body: String

  public init(atMs: Int? = nil, author: String? = nil, body: String) {
    self.atMs = atMs
    self.author = author
    self.body = body
  }

  enum CodingKeys: String, CodingKey {
    case atMs = "at_ms"
    case author
    case body
  }
}

/// Ce que les relectures décident, selon les règles du dépôt.
public enum PullDecision: String, Codable, Hashable, Sendable, CaseIterable {
  case approved
  case changesRequested = "changes_requested"
  case required
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public struct PullDetail: Codable, Hashable, Sendable {
  public var added: Int
  /// Une relecture est demandée au compte connecté, ou à une de ses équipes.
  public var asked: Bool
  /// `null` si le compte n'existe plus.
  public var author: String?
  public var base: String
  /// Branche proposée, et celle qui la recevrait.
  public var branch: String
  public var changedFiles: Int
  public var checks: CheckState?
  public var comments: Int?
  /// `null` tant que GitHub ne l'a pas calculé.
  public var conflict: Bool?
  public var createdAtMs: Int?
  public var decision: PullDecision?
  public var draft: Bool
  /// Commit proposé, à redonner pour relire ou fusionner : c'est celui-là qui a été lu.
  public var head: String
  /// Ouverte par le compte connecté.
  public var mine: Bool
  public var number: Int
  public var removed: Int
  /// Le compte connecté a déjà relu ce dernier commit.
  public var reviewed: Bool
  public var state: PullState
  public var title: String
  public var updatedAtMs: Int?
  public var url: String
  public var body: String
  /// Le compte connecté a le droit de fusionner dans ce dépôt.
  public var canMerge: Bool
  public var checksList: [PullCheck]
  /// Nombre total de vérifications : `checks_list` peut en montrer moins.
  public var checksTotal: Int
  public var commentsList: [PullComment]
  public var commits: Int?
  /// Vrai si une partie de la discussion ne figure pas ici.
  public var discussionTruncated: Bool
  /// Un fichier sans `patch` est binaire ou trop gros pour GitHub.
  public var files: [FileChange]
  /// Vrai si la liste des fichiers a été raccourcie.
  public var filesTruncated: Bool
  public var merge: MergeReadiness
  /// Fusion déjà demandée : GitHub la fera à son tour, ou une fois les vérifications passées.
  public var mergePending: Bool
  /// Façons de fusionner permises par le dépôt, l'habituelle d'abord.
  public var methods: [MergeMethod]
  /// Dernier avis de chacun.
  public var opinions: [PullReview]
  /// `proprietaire/depot`.
  public var repository: String
  /// Relectures accompagnées d'un texte, de la plus ancienne à la plus récente.
  public var reviews: [PullReview]
  public var threads: [PullThread]
  /// Comptes et équipes dont la relecture est attendue.
  public var waitingFor: [String]

  public init(added: Int, asked: Bool, author: String? = nil, base: String, branch: String, changedFiles: Int, checks: CheckState? = nil, comments: Int? = nil, conflict: Bool? = nil, createdAtMs: Int? = nil, decision: PullDecision? = nil, draft: Bool, head: String, mine: Bool, number: Int, removed: Int, reviewed: Bool, state: PullState, title: String, updatedAtMs: Int? = nil, url: String, body: String, canMerge: Bool, checksList: [PullCheck], checksTotal: Int, commentsList: [PullComment], commits: Int? = nil, discussionTruncated: Bool, files: [FileChange], filesTruncated: Bool, merge: MergeReadiness, mergePending: Bool, methods: [MergeMethod], opinions: [PullReview], repository: String, reviews: [PullReview], threads: [PullThread], waitingFor: [String]) {
    self.added = added
    self.asked = asked
    self.author = author
    self.base = base
    self.branch = branch
    self.changedFiles = changedFiles
    self.checks = checks
    self.comments = comments
    self.conflict = conflict
    self.createdAtMs = createdAtMs
    self.decision = decision
    self.draft = draft
    self.head = head
    self.mine = mine
    self.number = number
    self.removed = removed
    self.reviewed = reviewed
    self.state = state
    self.title = title
    self.updatedAtMs = updatedAtMs
    self.url = url
    self.body = body
    self.canMerge = canMerge
    self.checksList = checksList
    self.checksTotal = checksTotal
    self.commentsList = commentsList
    self.commits = commits
    self.discussionTruncated = discussionTruncated
    self.files = files
    self.filesTruncated = filesTruncated
    self.merge = merge
    self.mergePending = mergePending
    self.methods = methods
    self.opinions = opinions
    self.repository = repository
    self.reviews = reviews
    self.threads = threads
    self.waitingFor = waitingFor
  }

  enum CodingKeys: String, CodingKey {
    case added
    case asked
    case author
    case base
    case branch
    case changedFiles = "changed_files"
    case checks
    case comments
    case conflict
    case createdAtMs = "created_at_ms"
    case decision
    case draft
    case head
    case mine
    case number
    case removed
    case reviewed
    case state
    case title
    case updatedAtMs = "updated_at_ms"
    case url
    case body
    case canMerge = "can_merge"
    case checksList = "checks_list"
    case checksTotal = "checks_total"
    case commentsList = "comments_list"
    case commits
    case discussionTruncated = "discussion_truncated"
    case files
    case filesTruncated = "files_truncated"
    case merge
    case mergePending = "merge_pending"
    case methods
    case opinions
    case repository
    case reviews
    case threads
    case waitingFor = "waiting_for"
  }
}

public struct PullRepository: Codable, Hashable, Sendable {
  /// `proprietaire/depot`.
  public var name: String
  /// Nombre total de pull requests ouvertes : `pulls` peut en montrer moins.
  public var open: Int?
  /// Projets du serveur dont c'est le dépôt distant, au moins un.
  public var projects: [String]
  /// Pull requests ouvertes, la dernière modifiée d'abord.
  public var pulls: [Pull]
  /// Faux si GitHub n'a pas montré ce dépôt à ce compte.
  public var readable: Bool

  public init(name: String, open: Int? = nil, projects: [String], pulls: [Pull], readable: Bool) {
    self.name = name
    self.open = open
    self.projects = projects
    self.pulls = pulls
    self.readable = readable
  }
}

public struct PullReview: Codable, Hashable, Sendable {
  public var atMs: Int?
  public var author: String?
  public var body: String
  /// Porte sur un commit plus ancien que le dernier.
  public var outdated: Bool
  public var verdict: PullVerdict

  public init(atMs: Int? = nil, author: String? = nil, body: String, outdated: Bool, verdict: PullVerdict) {
    self.atMs = atMs
    self.author = author
    self.body = body
    self.outdated = outdated
    self.verdict = verdict
  }

  enum CodingKeys: String, CodingKey {
    case atMs = "at_ms"
    case author
    case body
    case outdated
    case verdict
  }
}

public enum PullState: String, Codable, Hashable, Sendable, CaseIterable {
  case open
  case merged
  case closed
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

/// Discussion attachée à une ligne.
public struct PullThread: Codable, Hashable, Sendable {
  public var comments: [PullComment]
  public var line: Int?
  public var outdated: Bool
  public var path: String
  public var resolved: Bool

  public init(comments: [PullComment], line: Int? = nil, outdated: Bool, path: String, resolved: Bool) {
    self.comments = comments
    self.line = line
    self.outdated = outdated
    self.path = path
    self.resolved = resolved
  }
}

public enum PullVerdict: String, Codable, Hashable, Sendable, CaseIterable {
  case approve
  case requestChanges = "request_changes"
  case comment
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public struct Pulls: Codable, Hashable, Sendable {
  public var access: PullAccess
  /// Nom du compte GitHub connecté.
  public var me: String?
  public var readAtMs: Int
  public var repositories: [PullRepository]

  public init(access: PullAccess, me: String? = nil, readAtMs: Int, repositories: [PullRepository]) {
    self.access = access
    self.me = me
    self.readAtMs = readAtMs
    self.repositories = repositories
  }

  enum CodingKeys: String, CodingKey {
    case access
    case me
    case readAtMs = "read_at_ms"
    case repositories
  }
}

/// Activité affichée par l'appareil : `PUT /v1/push/activity`. Sans jeton : elle est terminée.
public struct PushActivity: Codable, Hashable, Sendable {
  /// Début de l'activité : iOS les arrête toutes après huit heures.
  public var startedAtMs: Int
  public var token: String?

  public init(startedAtMs: Int, token: String? = nil) {
    self.startedAtMs = startedAtMs
    self.token = token
  }

  enum CodingKeys: String, CodingKey {
    case startedAtMs = "started_at_ms"
    case token
  }
}

/// Inscription de l'appareil qui appelle : `PUT /v1/push/device`. Remplace la précédente.
public struct PushDevice: Codable, Hashable, Sendable {
  /// Jeton des notifications ordinaires. Absent si l'utilisateur les a refusées.
  public var alertToken: String?
  /// Identifiant de l'app.
  public var bundle: String
  public var environment: PushEnvironment
  public var preferences: PushPreferences?
  /// Clé AES de 256 bits créée par l'appareil, en base64.
  public var sealKey: String
  /// Jeton qui permet de lancer une activité app fermée.
  public var startToken: String?

  public init(alertToken: String? = nil, bundle: String, environment: PushEnvironment, preferences: PushPreferences? = nil, sealKey: String, startToken: String? = nil) {
    self.alertToken = alertToken
    self.bundle = bundle
    self.environment = environment
    self.preferences = preferences
    self.sealKey = sealKey
    self.startToken = startToken
  }

  enum CodingKeys: String, CodingKey {
    case alertToken = "alert_token"
    case bundle
    case environment
    case preferences
    case sealKey = "seal_key"
    case startToken = "start_token"
  }
}

/// Serveur d'Apple qui connaît le jeton : une app lancée par Xcode n'a pas le même que celle de
/// TestFlight ou de l'App Store.
public enum PushEnvironment: String, Codable, Hashable, Sendable, CaseIterable {
  case sandbox
  case production
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

/// Clé APNs du compte développeur : `PUT /v1/push/key`. Jamais rendue ensuite.
public struct PushKey: Codable, Hashable, Sendable {
  /// Dix caractères, affichés par Apple à côté de la clé.
  public var keyId: String
  /// Contenu du fichier `.p8`.
  public var pem: String
  /// Identifiant de l'équipe, dix caractères.
  public var teamId: String

  public init(keyId: String, pem: String, teamId: String) {
    self.keyId = keyId
    self.pem = pem
    self.teamId = teamId
  }

  enum CodingKeys: String, CodingKey {
    case keyId = "key_id"
    case pem
    case teamId = "team_id"
  }
}

public struct PushKeyInfo: Codable, Hashable, Sendable {
  public var keyId: String
  public var teamId: String

  public init(keyId: String, teamId: String) {
    self.keyId = keyId
    self.teamId = teamId
  }

  enum CodingKeys: String, CodingKey {
    case keyId = "key_id"
    case teamId = "team_id"
  }
}

/// Dernier envoi pour cet appareil.
public struct PushOutcome: Codable, Hashable, Sendable {
  public var accepted: Bool
  public var atMs: Int
  /// Raison donnée par Apple (`BadDeviceToken`…), ou `unreachable`.
  public var reason: String?

  public init(accepted: Bool, atMs: Int, reason: String? = nil) {
    self.accepted = accepted
    self.atMs = atMs
    self.reason = reason
  }

  enum CodingKeys: String, CodingKey {
    case accepted
    case atMs = "at_ms"
    case reason
  }
}

/// Ce que l'utilisateur veut recevoir.
public struct PushPreferences: Codable, Hashable, Sendable {
  /// Activité en direct : Dynamic Island et écran verrouillé.
  public var activity: Bool
  /// Questions et autorisations.
  public var asks: Bool
  /// Un agent a fini.
  public var done: Bool
  /// Un compte a atteint sa limite.
  public var limits: Bool

  public init(activity: Bool = true, asks: Bool = true, done: Bool = true, limits: Bool = true) {
    self.activity = activity
    self.asks = asks
    self.done = done
    self.limits = limits
  }

  enum CodingKeys: String, CodingKey {
    case activity
    case asks
    case done
    case limits
  }

  public init(from decoder: any Decoder) throws {
    let box = try decoder.container(keyedBy: CodingKeys.self)
    activity = try box.decodeIfPresent(Bool.self, forKey: .activity) ?? true
    asks = try box.decodeIfPresent(Bool.self, forKey: .asks) ?? true
    done = try box.decodeIfPresent(Bool.self, forKey: .done) ?? true
    limits = try box.decodeIfPresent(Bool.self, forKey: .limits) ?? true
  }
}

public struct PushStatus: Codable, Hashable, Sendable {
  /// L'agent connaît le jeton d'une activité affichée par cet appareil.
  public var activity: Bool
  public var key: PushKeyInfo?
  public var last: PushOutcome?
  /// Cet appareil est inscrit.
  public var registered: Bool

  public init(activity: Bool, key: PushKeyInfo? = nil, last: PushOutcome? = nil, registered: Bool) {
    self.activity = activity
    self.key = key
    self.last = last
    self.registered = registered
  }
}

public struct QuestionOption: Codable, Hashable, Sendable {
  public var description: String?
  public var label: String
  /// Aperçu en texte ou en Markdown proposé avec l'option.
  public var preview: String?

  public init(description: String? = nil, label: String, preview: String? = nil) {
    self.description = description
    self.label = label
    self.preview = preview
  }
}

public struct Queue: Codable, Hashable, Sendable {
  public var hold: QueueHold?
  /// Dans l'ordre d'envoi.
  public var items: [QueuedMessage]
  /// Prochain envoi, quand la limite du compte le retient.
  public var resumesAtMs: Int?

  public init(hold: QueueHold? = nil, items: [QueuedMessage], resumesAtMs: Int? = nil) {
    self.hold = hold
    self.items = items
    self.resumesAtMs = resumesAtMs
  }

  enum CodingKeys: String, CodingKey {
    case hold
    case items
    case resumesAtMs = "resumes_at_ms"
  }
}

/// Ce qui retient la demande suivante. Rien, quand l'outil travaille encore.
public enum QueueHold: String, Codable, Hashable, Sendable, CaseIterable {
  case paused
  case limit
  case closed
  case question
  case failed
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public struct QueuedMessage: Codable, Hashable, Sendable, Identifiable {
  public var atMs: Int
  public var id: String
  /// Images déposées par `POST /v1/sessions/{id}/images`, dans l'ordre.
  public var images: [String]
  /// Reprend le travail arrêté par la limite du compte. Il n'y en a qu'une, en tête.
  public var resume: Bool
  public var text: String

  public init(atMs: Int, id: String, images: [String] = [], resume: Bool = false, text: String) {
    self.atMs = atMs
    self.id = id
    self.images = images
    self.resume = resume
    self.text = text
  }

  enum CodingKeys: String, CodingKey {
    case atMs = "at_ms"
    case id
    case images
    case resume
    case text
  }

  public init(from decoder: any Decoder) throws {
    let box = try decoder.container(keyedBy: CodingKeys.self)
    atMs = try box.decode(Int.self, forKey: .atMs)
    id = try box.decode(String.self, forKey: .id)
    images = try box.decodeIfPresent([String].self, forKey: .images) ?? []
    resume = try box.decodeIfPresent(Bool.self, forKey: .resume) ?? false
    text = try box.decode(String.self, forKey: .text)
  }
}

/// Limite d'un compte sur une fenêtre de temps.
public struct RateLimit: Codable, Hashable, Sendable {
  public var resetsAtMs: Int?
  public var usedPercent: Double
  /// Durée de la fenêtre : 300 pour cinq heures, 10080 pour sept jours.
  public var windowMinutes: Int

  public init(resetsAtMs: Int? = nil, usedPercent: Double, windowMinutes: Int) {
    self.resetsAtMs = resetsAtMs
    self.usedPercent = usedPercent
    self.windowMinutes = windowMinutes
  }

  enum CodingKeys: String, CodingKey {
    case resetsAtMs = "resets_at_ms"
    case usedPercent = "used_percent"
    case windowMinutes = "window_minutes"
  }
}

public struct RateLimits: Codable, Hashable, Sendable {
  public var limits: [RateLimit]
  public var observedAtMs: Int
  public var source: UsageSource

  public init(limits: [RateLimit], observedAtMs: Int, source: UsageSource) {
    self.limits = limits
    self.observedAtMs = observedAtMs
    self.source = source
  }

  enum CodingKeys: String, CodingKey {
    case limits
    case observedAtMs = "observed_at_ms"
    case source
  }
}

public struct ReadFile: Codable, Hashable, Sendable {
  public var path: String
  public var stamp: String

  public init(path: String, stamp: String) {
    self.path = path
    self.stamp = stamp
  }
}

/// Copie de travail retirée : `DELETE /v1/projects/{id}/copies`.
public struct RemovedCopy: Codable, Hashable, Sendable {
  /// Branche gardée : ses commits ne sont pas tous ailleurs, ou Relay ne l'a pas créée.
  public var keptBranch: String?

  public init(keptBranch: String? = nil) {
    self.keptBranch = keptBranch
  }

  enum CodingKeys: String, CodingKey {
    case keptBranch = "kept_branch"
  }
}

public struct RenameSession: Codable, Hashable, Sendable {
  public var name: String

  public init(name: String) {
    self.name = name
  }
}

public enum RequestContent: Codable, Hashable, Sendable {
  /// Autorisation d'utiliser un outil. `tool.files` montre la modification proposée.
  case approval(Approval)
  case questions(Questions)
  /// Dossier à approuver avant que l'outil ne démarre. `allow_always` vaut pour les suivants.
  case folder(Folder)
  /// Plan à approuver, en Markdown.
  case plan(Plan)
  /// Forme d'un agent plus récent.
  case unknown

  public struct Approval: Codable, Hashable, Sendable {
    public var choices: [ApprovalChoice]
    public var reason: String?
    public var tool: ChatTool

    public init(choices: [ApprovalChoice], reason: String? = nil, tool: ChatTool) {
      self.choices = choices
      self.reason = reason
      self.tool = tool
    }
  }

  public struct Questions: Codable, Hashable, Sendable {
    public var questions: [ChatQuestion]

    public init(questions: [ChatQuestion]) {
      self.questions = questions
    }
  }

  public struct Folder: Codable, Hashable, Sendable {
    public var choices: [ApprovalChoice]
    public var path: String

    public init(choices: [ApprovalChoice], path: String) {
      self.choices = choices
      self.path = path
    }
  }

  public struct Plan: Codable, Hashable, Sendable {
    public var choices: [ApprovalChoice]
    public var plan: String

    public init(choices: [ApprovalChoice], plan: String) {
      self.choices = choices
      self.plan = plan
    }
  }

  private enum Tag: String, CodingKey { case type }

  public init(from decoder: any Decoder) throws {
    switch try decoder.container(keyedBy: Tag.self).decode(String.self, forKey: .type) {
    case "approval": self = .approval(try Approval(from: decoder))
    case "questions": self = .questions(try Questions(from: decoder))
    case "folder": self = .folder(try Folder(from: decoder))
    case "plan": self = .plan(try Plan(from: decoder))
    default: self = .unknown
    }
  }

  public func encode(to encoder: any Encoder) throws {
    var box = encoder.container(keyedBy: Tag.self)
    switch self {
    case .approval(let value):
      try box.encode("approval", forKey: .type)
      try value.encode(to: encoder)
    case .questions(let value):
      try box.encode("questions", forKey: .type)
      try value.encode(to: encoder)
    case .folder(let value):
      try box.encode("folder", forKey: .type)
      try value.encode(to: encoder)
    case .plan(let value):
      try box.encode("plan", forKey: .type)
      try value.encode(to: encoder)
    case .unknown: try box.encode("unknown", forKey: .type)
    }
  }
}

public struct RestorePoint: Codable, Hashable, Sendable, Identifiable {
  public var atMs: Int
  public var id: String
  public var kind: PointKind
  /// Début de la demande qui a suivi.
  public var text: String?

  public init(atMs: Int, id: String, kind: PointKind, text: String? = nil) {
    self.atMs = atMs
    self.id = id
    self.kind = kind
    self.text = text
  }

  enum CodingKeys: String, CodingKey {
    case atMs = "at_ms"
    case id
    case kind
    case text
  }
}

/// `POST /v1/sessions/{id}/points/{point}/restore`.
public struct Restored: Codable, Hashable, Sendable {
  public var files: Int
  /// État gardé juste avant : le rétablir annule ce retour.
  public var undo: RestorePoint

  public init(files: Int, undo: RestorePoint) {
    self.files = files
    self.undo = undo
  }
}

/// Avis à publier sur GitHub, au nom du compte connecté.
public struct ReviewPull: Codable, Hashable, Sendable {
  /// Facultatif pour un accord, obligatoire sinon.
  public var body: String
  /// Commit lu.
  public var head: String
  public var verdict: PullVerdict

  public init(body: String = "", head: String, verdict: PullVerdict) {
    self.body = body
    self.head = head
    self.verdict = verdict
  }

  enum CodingKeys: String, CodingKey {
    case body
    case head
    case verdict
  }

  public init(from decoder: any Decoder) throws {
    let box = try decoder.container(keyedBy: CodingKeys.self)
    body = try box.decodeIfPresent(String.self, forKey: .body) ?? ""
    head = try box.decode(String.self, forKey: .head)
    verdict = try box.decode(PullVerdict.self, forKey: .verdict)
  }
}

/// Quand la tâche passe, à l'heure du fuseau de la tâche.
public enum Rhythm: Codable, Hashable, Sendable {
  case once(Once)
  /// Au moins un jour. Tous les jours : les sept.
  case weekly(Weekly)
  /// Un mois plus court passe son dernier jour.
  case monthly(Monthly)
  /// Forme d'un agent plus récent.
  case unknown

  public struct Once: Codable, Hashable, Sendable {
    public var atMs: Int

    public init(atMs: Int) {
      self.atMs = atMs
    }

    enum CodingKeys: String, CodingKey {
      case atMs = "at_ms"
    }
  }

  public struct Weekly: Codable, Hashable, Sendable {
    /// `HH:MM`, sur 24 heures.
    public var at: String
    public var days: [Weekday]

    public init(at: String, days: [Weekday]) {
      self.at = at
      self.days = days
    }
  }

  public struct Monthly: Codable, Hashable, Sendable {
    public var at: String
    /// De 1 à 31.
    public var day: Int

    public init(at: String, day: Int) {
      self.at = at
      self.day = day
    }
  }

  private enum Tag: String, CodingKey { case type }

  public init(from decoder: any Decoder) throws {
    switch try decoder.container(keyedBy: Tag.self).decode(String.self, forKey: .type) {
    case "once": self = .once(try Once(from: decoder))
    case "weekly": self = .weekly(try Weekly(from: decoder))
    case "monthly": self = .monthly(try Monthly(from: decoder))
    default: self = .unknown
    }
  }

  public func encode(to encoder: any Encoder) throws {
    var box = encoder.container(keyedBy: Tag.self)
    switch self {
    case .once(let value):
      try box.encode("once", forKey: .type)
      try value.encode(to: encoder)
    case .weekly(let value):
      try box.encode("weekly", forKey: .type)
      try value.encode(to: encoder)
    case .monthly(let value):
      try box.encode("monthly", forKey: .type)
      try value.encode(to: encoder)
    case .unknown: try box.encode("unknown", forKey: .type)
    }
  }
}

public struct Routine: Codable, Hashable, Sendable, Identifiable {
  /// Compte à utiliser. Par défaut, celui de la CLI.
  public var accountId: String?
  /// Travailler dans une copie du projet, toujours la même, plutôt que dans le dossier.
  public var copy: Bool
  public var cwd: String
  public var enabled: Bool
  /// Claude ou Codex.
  public var kind: SessionKind
  public var name: String
  public var rhythm: Rhythm
  /// La demande envoyée à l'outil.
  public var text: String
  /// Fuseau de l'appareil qui l'a réglée, `Europe/Paris`.
  public var timezone: String
  public var createdAtMs: Int
  public var id: String
  /// Absent si la tâche est arrêtée ou n'a plus de passage à venir.
  public var nextAtMs: Int?
  /// Dossier du projet, quand `cwd` est dans une de ses copies.
  public var projectPath: String?
  /// Derniers passages, le plus récent d'abord.
  public var runs: [RoutineRun]

  public init(accountId: String? = nil, copy: Bool = false, cwd: String, enabled: Bool, kind: SessionKind, name: String, rhythm: Rhythm, text: String, timezone: String, createdAtMs: Int, id: String, nextAtMs: Int? = nil, projectPath: String? = nil, runs: [RoutineRun]) {
    self.accountId = accountId
    self.copy = copy
    self.cwd = cwd
    self.enabled = enabled
    self.kind = kind
    self.name = name
    self.rhythm = rhythm
    self.text = text
    self.timezone = timezone
    self.createdAtMs = createdAtMs
    self.id = id
    self.nextAtMs = nextAtMs
    self.projectPath = projectPath
    self.runs = runs
  }

  enum CodingKeys: String, CodingKey {
    case accountId = "account_id"
    case copy
    case cwd
    case enabled
    case kind
    case name
    case rhythm
    case text
    case timezone
    case createdAtMs = "created_at_ms"
    case id
    case nextAtMs = "next_at_ms"
    case projectPath = "project_path"
    case runs
  }

  public init(from decoder: any Decoder) throws {
    let box = try decoder.container(keyedBy: CodingKeys.self)
    accountId = try box.decodeIfPresent(String.self, forKey: .accountId)
    copy = try box.decodeIfPresent(Bool.self, forKey: .copy) ?? false
    cwd = try box.decode(String.self, forKey: .cwd)
    enabled = try box.decode(Bool.self, forKey: .enabled)
    kind = try box.decode(SessionKind.self, forKey: .kind)
    name = try box.decode(String.self, forKey: .name)
    rhythm = try box.decode(Rhythm.self, forKey: .rhythm)
    text = try box.decode(String.self, forKey: .text)
    timezone = try box.decode(String.self, forKey: .timezone)
    createdAtMs = try box.decode(Int.self, forKey: .createdAtMs)
    id = try box.decode(String.self, forKey: .id)
    nextAtMs = try box.decodeIfPresent(Int.self, forKey: .nextAtMs)
    projectPath = try box.decodeIfPresent(String.self, forKey: .projectPath)
    runs = try box.decode([RoutineRun].self, forKey: .runs)
  }
}

public enum RoutineOutcome: String, Codable, Hashable, Sendable, CaseIterable {
  case running
  case waiting
  case done
  case failed
  case limited
  case skipped
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

/// Un passage de la tâche.
public struct RoutineRun: Codable, Hashable, Sendable, Identifiable {
  /// Heure prévue, ou celle du lancement à la main.
  public var atMs: Int
  public var endedAtMs: Int?
  public var id: String
  public var outcome: RoutineOutcome
  /// Code stable : celui de l'erreur, `server_off` ou `still_running`.
  public var reason: String?
  /// Session du passage, tant qu'elle existe.
  public var sessionId: String?
  /// Début de la dernière réponse de l'outil.
  public var summary: String?

  public init(atMs: Int, endedAtMs: Int? = nil, id: String, outcome: RoutineOutcome, reason: String? = nil, sessionId: String? = nil, summary: String? = nil) {
    self.atMs = atMs
    self.endedAtMs = endedAtMs
    self.id = id
    self.outcome = outcome
    self.reason = reason
    self.sessionId = sessionId
    self.summary = summary
  }

  enum CodingKeys: String, CodingKey {
    case atMs = "at_ms"
    case endedAtMs = "ended_at_ms"
    case id
    case outcome
    case reason
    case sessionId = "session_id"
    case summary
  }
}

/// Ce que l'utilisateur choisit : `POST /v1/routines` et `PUT /v1/routines/{id}`.
public struct RoutineSettings: Codable, Hashable, Sendable {
  /// Compte à utiliser. Par défaut, celui de la CLI.
  public var accountId: String?
  /// Travailler dans une copie du projet, toujours la même, plutôt que dans le dossier.
  public var copy: Bool
  public var cwd: String
  public var enabled: Bool
  /// Claude ou Codex.
  public var kind: SessionKind
  public var name: String
  public var rhythm: Rhythm
  /// La demande envoyée à l'outil.
  public var text: String
  /// Fuseau de l'appareil qui l'a réglée, `Europe/Paris`.
  public var timezone: String

  public init(accountId: String? = nil, copy: Bool = false, cwd: String, enabled: Bool, kind: SessionKind, name: String, rhythm: Rhythm, text: String, timezone: String) {
    self.accountId = accountId
    self.copy = copy
    self.cwd = cwd
    self.enabled = enabled
    self.kind = kind
    self.name = name
    self.rhythm = rhythm
    self.text = text
    self.timezone = timezone
  }

  enum CodingKeys: String, CodingKey {
    case accountId = "account_id"
    case copy
    case cwd
    case enabled
    case kind
    case name
    case rhythm
    case text
    case timezone
  }

  public init(from decoder: any Decoder) throws {
    let box = try decoder.container(keyedBy: CodingKeys.self)
    accountId = try box.decodeIfPresent(String.self, forKey: .accountId)
    copy = try box.decodeIfPresent(Bool.self, forKey: .copy) ?? false
    cwd = try box.decode(String.self, forKey: .cwd)
    enabled = try box.decode(Bool.self, forKey: .enabled)
    kind = try box.decode(SessionKind.self, forKey: .kind)
    name = try box.decode(String.self, forKey: .name)
    rhythm = try box.decode(Rhythm.self, forKey: .rhythm)
    text = try box.decode(String.self, forKey: .text)
    timezone = try box.decode(String.self, forKey: .timezone)
  }
}

/// Image déposée pour une session, gardée quelques jours.
public struct SavedImage: Codable, Hashable, Sendable, Identifiable {
  /// À citer dans le message.
  public var id: String
  /// Emplacement sur le serveur : collé dans un terminal, il joint l'image.
  public var path: String

  public init(id: String, path: String) {
    self.id = id
    self.path = path
  }
}

public struct SavedPrompt: Codable, Hashable, Sendable, Identifiable {
  public var name: String
  /// Projet où la proposer. Partout, s'il est absent.
  public var projectPath: String?
  public var text: String
  public var createdAtMs: Int
  public var id: String

  public init(name: String, projectPath: String? = nil, text: String, createdAtMs: Int, id: String) {
    self.name = name
    self.projectPath = projectPath
    self.text = text
    self.createdAtMs = createdAtMs
    self.id = id
  }

  enum CodingKeys: String, CodingKey {
    case name
    case projectPath = "project_path"
    case text
    case createdAtMs = "created_at_ms"
    case id
  }
}

/// Une phrase trouvée. Les trois morceaux se lisent à la suite ; `matched` est ce qui correspond.
public struct SearchHit: Codable, Hashable, Sendable {
  public var after: String
  public var atMs: Int?
  public var before: String
  public var matched: String
  public var speaker: Speaker

  public init(after: String, atMs: Int? = nil, before: String, matched: String, speaker: Speaker) {
    self.after = after
    self.atMs = atMs
    self.before = before
    self.matched = matched
    self.speaker = speaker
  }

  enum CodingKeys: String, CodingKey {
    case after
    case atMs = "at_ms"
    case before
    case matched
    case speaker
  }
}

/// `GET /v1/search?q=…`. Majuscules et accents ne comptent pas ; tous les mots doivent être présents.
public struct SearchResults: Codable, Hashable, Sendable {
  /// La plus récente d'abord.
  public var conversations: [FoundConversation]
  /// Vrai si la recherche s'est arrêtée avant les conversations les plus anciennes.
  public var partial: Bool

  public init(conversations: [FoundConversation], partial: Bool) {
    self.conversations = conversations
    self.partial = partial
  }
}

/// Message envoyé : `POST /v1/sessions/{id}/chat/messages`.
///
/// Erreur `request_pending` (409) tant qu'une demande attend : le texte y répondrait par accident.
public struct SendMessage: Codable, Hashable, Sendable {
  /// Images déposées par `POST /v1/sessions/{id}/images`, dans l'ordre.
  public var images: [String]
  /// Peut être vide si une image est jointe.
  public var text: String

  public init(images: [String] = [], text: String) {
    self.images = images
    self.text = text
  }

  enum CodingKeys: String, CodingKey {
    case images
    case text
  }

  public init(from decoder: any Decoder) throws {
    let box = try decoder.container(keyedBy: CodingKeys.self)
    images = try box.decodeIfPresent([String].self, forKey: .images) ?? []
    text = try box.decode(String.self, forKey: .text)
  }
}

/// Message reçu sur `/v1/events`.
public enum ServerEvent: Codable, Hashable, Sendable {
  /// Premier message, ou client trop en retard : tout recharger.
  case resync
  case changed(Changed)
  case job(JobBody)
  /// Forme d'un agent plus récent.
  case unknown

  public struct Changed: Codable, Hashable, Sendable, Identifiable {
    public var id: String?
    public var topic: Topic

    public init(id: String? = nil, topic: Topic) {
      self.id = id
      self.topic = topic
    }
  }

  public struct JobBody: Codable, Hashable, Sendable {
    public var job: Job

    public init(job: Job) {
      self.job = job
    }
  }

  private enum Tag: String, CodingKey { case type }

  public init(from decoder: any Decoder) throws {
    switch try decoder.container(keyedBy: Tag.self).decode(String.self, forKey: .type) {
    case "resync": self = .resync
    case "changed": self = .changed(try Changed(from: decoder))
    case "job": self = .job(try JobBody(from: decoder))
    default: self = .unknown
    }
  }

  public func encode(to encoder: any Encoder) throws {
    var box = encoder.container(keyedBy: Tag.self)
    switch self {
    case .resync: try box.encode("resync", forKey: .type)
    case .changed(let value):
      try box.encode("changed", forKey: .type)
      try value.encode(to: encoder)
    case .job(let value):
      try box.encode("job", forKey: .type)
      try value.encode(to: encoder)
    case .unknown: try box.encode("unknown", forKey: .type)
    }
  }
}

public enum ServerMessage: Codable, Hashable, Sendable {
  /// Premier message. `resumed` : la suite exacte arrive, sans instantané.
  case hello(Hello)
  /// La prochaine trame binaire est un instantané : vider le terminal avant de l'écrire.
  case snapshot(Snapshot)
  case resized(Resized)
  /// La session est terminée ou interrompue. Le serveur ferme ensuite la connexion.
  case ended(Ended)
  /// Forme d'un agent plus récent.
  case unknown

  public struct Hello: Codable, Hashable, Sendable {
    public var cols: Int
    /// Change quand la numérotation repart de zéro. À renvoyer avec `since`.
    public var epoch: String
    public var resumed: Bool
    public var rows: Int
    public var sessionId: String

    public init(cols: Int, epoch: String, resumed: Bool, rows: Int, sessionId: String) {
      self.cols = cols
      self.epoch = epoch
      self.resumed = resumed
      self.rows = rows
      self.sessionId = sessionId
    }

    enum CodingKeys: String, CodingKey {
      case cols
      case epoch
      case resumed
      case rows
      case sessionId = "session_id"
    }
  }

  public struct Snapshot: Codable, Hashable, Sendable {
    public var cols: Int
    public var rows: Int

    public init(cols: Int, rows: Int) {
      self.cols = cols
      self.rows = rows
    }
  }

  public struct Resized: Codable, Hashable, Sendable {
    public var cols: Int
    public var rows: Int

    public init(cols: Int, rows: Int) {
      self.cols = cols
      self.rows = rows
    }
  }

  public struct Ended: Codable, Hashable, Sendable {
    public var interrupted: Bool

    public init(interrupted: Bool) {
      self.interrupted = interrupted
    }
  }

  private enum Tag: String, CodingKey { case type }

  public init(from decoder: any Decoder) throws {
    switch try decoder.container(keyedBy: Tag.self).decode(String.self, forKey: .type) {
    case "hello": self = .hello(try Hello(from: decoder))
    case "snapshot": self = .snapshot(try Snapshot(from: decoder))
    case "resized": self = .resized(try Resized(from: decoder))
    case "ended": self = .ended(try Ended(from: decoder))
    default: self = .unknown
    }
  }

  public func encode(to encoder: any Encoder) throws {
    var box = encoder.container(keyedBy: Tag.self)
    switch self {
    case .hello(let value):
      try box.encode("hello", forKey: .type)
      try value.encode(to: encoder)
    case .snapshot(let value):
      try box.encode("snapshot", forKey: .type)
      try value.encode(to: encoder)
    case .resized(let value):
      try box.encode("resized", forKey: .type)
      try value.encode(to: encoder)
    case .ended(let value):
      try box.encode("ended", forKey: .type)
      try value.encode(to: encoder)
    case .unknown: try box.encode("unknown", forKey: .type)
    }
  }
}

public struct ServiceInfo: Codable, Hashable, Sendable {
  /// Vrai si le service survit à la fermeture de toutes les connexions de l'utilisateur.
  public var linger: Bool?
  public var mode: ServiceMode

  public init(linger: Bool? = nil, mode: ServiceMode) {
    self.linger = linger
    self.mode = mode
  }
}

public enum ServiceMode: String, Codable, Hashable, Sendable, CaseIterable {
  case systemd
  case detached
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public struct Session: Codable, Hashable, Sendable, Identifiable {
  public var accountId: String?
  /// Sous-agents au travail, et ceux qui viennent de finir. Du plus ancien au plus récent.
  public var agents: [SessionAgent]
  /// Outil du catalogue, pour le genre `assistant`.
  public var assistant: String?
  public var cols: Int
  /// Identifiant de conversation Claude ou Codex, quand il est connu avec certitude.
  public var conversationId: String?
  public var createdAtMs: Int
  public var cwd: String
  /// Programme au premier plan, d'après tmux.
  public var foreground: String?
  public var id: String
  public var kind: SessionKind
  public var lastActivityMs: Int?
  /// Session qui dirige celle-ci, quand elle fait partie d'une équipe.
  public var lead: String?
  /// Le compte a refusé la dernière demande : sa limite d'utilisation est atteinte.
  public var limited: Bool
  public var name: String
  /// Même dossier dans le dépôt principal, quand la session travaille dans une copie du projet.
  public var projectPath: String?
  public var queueHold: QueueHold?
  /// Demandes à la suite, celle qui part comprise.
  public var queued: Int
  public var rows: Int
  public var state: SessionState
  /// Peut lancer d'autres agents, chacun dans sa copie du projet.
  public var team: Bool
  /// Tâche en cours, annoncée par Claude Code ou Codex dans le titre du terminal.
  /// Absent si l'utilisateur a choisi le nom de la session.
  public var title: String?
  /// Clients reliés en ce moment au terminal.
  public var viewers: Int
  /// Une question ou une autorisation attend l'utilisateur.
  public var waiting: Bool
  /// L'outil travaille ou non, d'après lui-même. Absent quand il ne le dit pas : terminal, outil du
  /// catalogue, session que l'agent vient de retrouver.
  public var working: Bool?

  public init(accountId: String? = nil, agents: [SessionAgent] = [], assistant: String? = nil, cols: Int, conversationId: String? = nil, createdAtMs: Int, cwd: String, foreground: String? = nil, id: String, kind: SessionKind, lastActivityMs: Int? = nil, lead: String? = nil, limited: Bool = false, name: String, projectPath: String? = nil, queueHold: QueueHold? = nil, queued: Int = 0, rows: Int, state: SessionState, team: Bool = false, title: String? = nil, viewers: Int, waiting: Bool = false, working: Bool? = nil) {
    self.accountId = accountId
    self.agents = agents
    self.assistant = assistant
    self.cols = cols
    self.conversationId = conversationId
    self.createdAtMs = createdAtMs
    self.cwd = cwd
    self.foreground = foreground
    self.id = id
    self.kind = kind
    self.lastActivityMs = lastActivityMs
    self.lead = lead
    self.limited = limited
    self.name = name
    self.projectPath = projectPath
    self.queueHold = queueHold
    self.queued = queued
    self.rows = rows
    self.state = state
    self.team = team
    self.title = title
    self.viewers = viewers
    self.waiting = waiting
    self.working = working
  }

  enum CodingKeys: String, CodingKey {
    case accountId = "account_id"
    case agents
    case assistant
    case cols
    case conversationId = "conversation_id"
    case createdAtMs = "created_at_ms"
    case cwd
    case foreground
    case id
    case kind
    case lastActivityMs = "last_activity_ms"
    case lead
    case limited
    case name
    case projectPath = "project_path"
    case queueHold = "queue_hold"
    case queued
    case rows
    case state
    case team
    case title
    case viewers
    case waiting
    case working
  }

  public init(from decoder: any Decoder) throws {
    let box = try decoder.container(keyedBy: CodingKeys.self)
    accountId = try box.decodeIfPresent(String.self, forKey: .accountId)
    agents = try box.decodeIfPresent([SessionAgent].self, forKey: .agents) ?? []
    assistant = try box.decodeIfPresent(String.self, forKey: .assistant)
    cols = try box.decode(Int.self, forKey: .cols)
    conversationId = try box.decodeIfPresent(String.self, forKey: .conversationId)
    createdAtMs = try box.decode(Int.self, forKey: .createdAtMs)
    cwd = try box.decode(String.self, forKey: .cwd)
    foreground = try box.decodeIfPresent(String.self, forKey: .foreground)
    id = try box.decode(String.self, forKey: .id)
    kind = try box.decode(SessionKind.self, forKey: .kind)
    lastActivityMs = try box.decodeIfPresent(Int.self, forKey: .lastActivityMs)
    lead = try box.decodeIfPresent(String.self, forKey: .lead)
    limited = try box.decodeIfPresent(Bool.self, forKey: .limited) ?? false
    name = try box.decode(String.self, forKey: .name)
    projectPath = try box.decodeIfPresent(String.self, forKey: .projectPath)
    queueHold = try box.decodeIfPresent(QueueHold.self, forKey: .queueHold)
    queued = try box.decodeIfPresent(Int.self, forKey: .queued) ?? 0
    rows = try box.decode(Int.self, forKey: .rows)
    state = try box.decode(SessionState.self, forKey: .state)
    team = try box.decodeIfPresent(Bool.self, forKey: .team) ?? false
    title = try box.decodeIfPresent(String.self, forKey: .title)
    viewers = try box.decode(Int.self, forKey: .viewers)
    waiting = try box.decodeIfPresent(Bool.self, forKey: .waiting) ?? false
    working = try box.decodeIfPresent(Bool.self, forKey: .working)
  }
}

/// Sous-agent, tel qu'on le montre sous sa session. Le détail est dans le fil de la conversation.
public struct SessionAgent: Codable, Hashable, Sendable, Identifiable {
  public var endedAtMs: Int?
  public var id: String
  public var kind: String?
  public var startedAtMs: Int?
  public var state: ToolState
  public var title: String?

  public init(endedAtMs: Int? = nil, id: String, kind: String? = nil, startedAtMs: Int? = nil, state: ToolState, title: String? = nil) {
    self.endedAtMs = endedAtMs
    self.id = id
    self.kind = kind
    self.startedAtMs = startedAtMs
    self.state = state
    self.title = title
  }

  enum CodingKeys: String, CodingKey {
    case endedAtMs = "ended_at_ms"
    case id
    case kind
    case startedAtMs = "started_at_ms"
    case state
    case title
  }
}

public enum SessionKind: String, Codable, Hashable, Sendable, CaseIterable {
  case shell
  case claude
  case codex
  case assistant
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public enum SessionState: String, Codable, Hashable, Sendable, CaseIterable {
  case running
  case interrupted
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public struct SessionUsage: Codable, Hashable, Sendable {
  /// Fin de vie du cache de la conversation, d'après sa dernière réponse.
  public var cacheExpiresAtMs: Int?
  /// Tokens que la conversation fait relire à chaque message.
  public var contextTokens: Int?
  /// Part de la fenêtre de contexte occupée, si la CLI la donne.
  public var contextUsedPercent: Double?
  public var conversationId: String
  /// Estimation en dollars faite par la CLI au tarif public.
  public var costUsd: Double?
  public var model: String?
  public var observedAtMs: Int?
  public var sessionId: String
  public var tokens: TokenUsage?

  public init(cacheExpiresAtMs: Int? = nil, contextTokens: Int? = nil, contextUsedPercent: Double? = nil, conversationId: String, costUsd: Double? = nil, model: String? = nil, observedAtMs: Int? = nil, sessionId: String, tokens: TokenUsage? = nil) {
    self.cacheExpiresAtMs = cacheExpiresAtMs
    self.contextTokens = contextTokens
    self.contextUsedPercent = contextUsedPercent
    self.conversationId = conversationId
    self.costUsd = costUsd
    self.model = model
    self.observedAtMs = observedAtMs
    self.sessionId = sessionId
    self.tokens = tokens
  }

  enum CodingKeys: String, CodingKey {
    case cacheExpiresAtMs = "cache_expires_at_ms"
    case contextTokens = "context_tokens"
    case contextUsedPercent = "context_used_percent"
    case conversationId = "conversation_id"
    case costUsd = "cost_usd"
    case model
    case observedAtMs = "observed_at_ms"
    case sessionId = "session_id"
    case tokens
  }
}

public struct SetQueue: Codable, Hashable, Sendable {
  public var paused: Bool

  public init(paused: Bool) {
    self.paused = paused
  }
}

public struct SetVoice: Codable, Hashable, Sendable {
  /// Absente : garder celle déjà enregistrée pour ce même service.
  public var key: String?
  public var language: String?
  public var model: String?
  public var service: VoiceService
  /// Pour `own` seulement, vue depuis le serveur : `http://127.0.0.1:8080`.
  public var url: String?

  public init(key: String? = nil, language: String? = nil, model: String? = nil, service: VoiceService, url: String? = nil) {
    self.key = key
    self.language = language
    self.model = model
    self.service = service
    self.url = url
  }
}

/// Port ouvert sur le serveur par un programme de l'utilisateur lancé dans un projet, et qui répond en
/// HTTP : l'app en développement d'un dépôt ou d'un de ses worktrees.
public struct Site: Codable, Hashable, Sendable {
  /// Branche de ce dossier. `None` hors de Git ou détaché.
  public var branch: String?
  /// Racine du projet ou du worktree où il a été lancé.
  public var folder: String
  /// Adresse à joindre depuis le serveur lui-même : `127.0.0.1` ou `::1`.
  public var host: String
  /// Vrai si l'accueil est une page. Sinon, sans doute une API.
  public var page: Bool
  public var port: Int
  /// Programme qui écoute, par exemple `node`.
  public var program: String
  public var projectId: String

  public init(branch: String? = nil, folder: String, host: String, page: Bool, port: Int, program: String, projectId: String) {
    self.branch = branch
    self.folder = folder
    self.host = host
    self.page = page
    self.port = port
    self.program = program
    self.projectId = projectId
  }

  enum CodingKeys: String, CodingKey {
    case branch
    case folder
    case host
    case page
    case port
    case program
    case projectId = "project_id"
  }
}

public enum Speaker: String, Codable, Hashable, Sendable, CaseIterable {
  case user
  case assistant
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

/// Confie un ticket à un agent, dans une copie du projet : `POST /v1/projects/{id}/issues/{number}/start`.
/// Il ouvre la pull request ; personne d'autre que l'utilisateur ne la fusionne.
public struct StartIssue: Codable, Hashable, Sendable {
  public var accountId: String?
  /// Claude ou Codex.
  public var kind: SessionKind
  /// Consignes ajoutées par l'utilisateur.
  public var note: String?

  public init(accountId: String? = nil, kind: SessionKind, note: String? = nil) {
    self.accountId = accountId
    self.kind = kind
    self.note = note
  }

  enum CodingKeys: String, CodingKey {
    case accountId = "account_id"
    case kind
    case note
  }
}

/// Continuer une conversation avec un autre compte du même outil : `POST /v1/sessions/{id}/account`.
public struct SwitchAccount: Codable, Hashable, Sendable {
  public var accountId: String

  public init(accountId: String) {
    self.accountId = accountId
  }

  enum CodingKeys: String, CodingKey {
    case accountId = "account_id"
  }
}

public enum TaskState: String, Codable, Hashable, Sendable, CaseIterable {
  case pending
  case active
  case done
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public struct Ticket: Codable, Hashable, Sendable {
  public var assignees: [String]
  public var author: String?
  public var comments: Int?
  public var createdAtMs: Int?
  public var labels: [IssueLabel]
  /// Confié au compte connecté.
  public var mine: Bool
  public var number: Int
  /// Pull requests ouvertes qui le fermeraient.
  public var pulls: [Int]
  /// Session que Relay a ouverte pour lui, tant qu'elle existe.
  public var sessionId: String?
  public var title: String
  public var updatedAtMs: Int?
  public var url: String

  public init(assignees: [String], author: String? = nil, comments: Int? = nil, createdAtMs: Int? = nil, labels: [IssueLabel], mine: Bool, number: Int, pulls: [Int], sessionId: String? = nil, title: String, updatedAtMs: Int? = nil, url: String) {
    self.assignees = assignees
    self.author = author
    self.comments = comments
    self.createdAtMs = createdAtMs
    self.labels = labels
    self.mine = mine
    self.number = number
    self.pulls = pulls
    self.sessionId = sessionId
    self.title = title
    self.updatedAtMs = updatedAtMs
    self.url = url
  }

  enum CodingKeys: String, CodingKey {
    case assignees
    case author
    case comments
    case createdAtMs = "created_at_ms"
    case labels
    case mine
    case number
    case pulls
    case sessionId = "session_id"
    case title
    case updatedAtMs = "updated_at_ms"
    case url
  }
}

public struct TmuxInfo: Codable, Hashable, Sendable {
  /// Vrai si Relay utilise son propre binaire tmux.
  public var bundled: Bool
  public var running: Bool
  public var version: String?

  public init(bundled: Bool, running: Bool, version: String? = nil) {
    self.bundled = bundled
    self.running = running
    self.version = version
  }
}

public struct TokenUsage: Codable, Hashable, Sendable {
  public var cacheRead: Int
  public var cacheWrite: Int
  /// Jetons d'entrée hors cache.
  public var input: Int
  public var output: Int

  public init(cacheRead: Int, cacheWrite: Int, input: Int, output: Int) {
    self.cacheRead = cacheRead
    self.cacheWrite = cacheWrite
    self.input = input
    self.output = output
  }

  enum CodingKeys: String, CodingKey {
    case cacheRead = "cache_read"
    case cacheWrite = "cache_write"
    case input
    case output
  }
}

public struct Tool: Codable, Hashable, Sendable, Identifiable {
  public var id: ToolId
  /// Commande qui serait exécutée pour l'installation.
  public var installCommand: String
  public var installed: Bool
  /// Dernière version publiée. `null` si elle n'a pas pu être vérifiée.
  public var latestVersion: String?
  public var method: InstallMethod?
  public var name: String
  /// Autres copies trouvées, que Relay n'utilise pas.
  public var otherPaths: [String]
  public var path: String?
  public var updateAvailable: Bool?
  /// Commande qui serait exécutée pour la mise à jour.
  public var updateCommand: String?
  public var version: String?

  public init(id: ToolId, installCommand: String, installed: Bool, latestVersion: String? = nil, method: InstallMethod? = nil, name: String, otherPaths: [String], path: String? = nil, updateAvailable: Bool? = nil, updateCommand: String? = nil, version: String? = nil) {
    self.id = id
    self.installCommand = installCommand
    self.installed = installed
    self.latestVersion = latestVersion
    self.method = method
    self.name = name
    self.otherPaths = otherPaths
    self.path = path
    self.updateAvailable = updateAvailable
    self.updateCommand = updateCommand
    self.version = version
  }

  enum CodingKeys: String, CodingKey {
    case id
    case installCommand = "install_command"
    case installed
    case latestVersion = "latest_version"
    case method
    case name
    case otherPaths = "other_paths"
    case path
    case updateAvailable = "update_available"
    case updateCommand = "update_command"
    case version
  }
}

/// Ce que fait un outil, pour choisir son icône et sa phrase.
public enum ToolAction: String, Codable, Hashable, Sendable, CaseIterable {
  case command
  case read
  case edit
  case search
  case web
  case agent
  case tasks
  case question
  case plan
  case mcp
  case other
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

/// CLI d'agent IA prise en charge.
public enum ToolId: String, Codable, Hashable, Sendable, CaseIterable {
  case claude
  case codex
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public enum ToolState: String, Codable, Hashable, Sendable, CaseIterable {
  case running
  case done
  case failed
  case denied
  case stopped
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public struct ToolUsage: Codable, Hashable, Sendable {
  public var tokens: TokenUsage
  public var tool: ToolId

  public init(tokens: TokenUsage, tool: ToolId) {
    self.tokens = tokens
    self.tool = tool
  }
}

/// Sujet dont l'état a changé : le client recharge la ressource correspondante.
public enum Topic: String, Codable, Hashable, Sendable, CaseIterable {
  case sessions
  case projects
  case tools
  case accounts
  case usage
  case chat
  case devices
  case update
  case mcp
  case routines
  case prompts
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public struct Transcript: Codable, Hashable, Sendable {
  /// Vide si rien n'a été dit.
  public var text: String

  public init(text: String) {
    self.text = text
  }
}

public struct UnsavedFile: Codable, Hashable, Sendable {
  public var added: Int
  /// Morceaux au format unifié (`@@ … @@`, puis ` `, `+`, `-`), sans en-tête de fichier.
  public var patch: String
  /// Relatif au dossier de la session quand le fichier s'y trouve.
  public var path: String
  public var removed: Int
  public var truncated: Bool
  public var change: ChangeKind
  /// Ancien chemin d'un fichier renommé.
  public var from: String?
  /// Change avec le contenu. À rendre dans `CommitChanges`, pour n'enregistrer que ce qui a été lu.
  public var stamp: String

  public init(added: Int, patch: String, path: String, removed: Int, truncated: Bool, change: ChangeKind, from: String? = nil, stamp: String) {
    self.added = added
    self.patch = patch
    self.path = path
    self.removed = removed
    self.truncated = truncated
    self.change = change
    self.from = from
    self.stamp = stamp
  }
}

public struct Usage: Codable, Hashable, Sendable {
  public var accounts: [AccountUsage]
  /// Nombre de jours couverts par les totaux.
  public var days: Int
  /// Vrai tant que la première lecture des journaux n'est pas terminée.
  public var indexing: Bool
  /// Du plus gros au plus petit.
  public var projects: [ProjectUsage]
  public var sessions: [SessionUsage]

  public init(accounts: [AccountUsage], days: Int, indexing: Bool, projects: [ProjectUsage] = [], sessions: [SessionUsage]) {
    self.accounts = accounts
    self.days = days
    self.indexing = indexing
    self.projects = projects
    self.sessions = sessions
  }

  enum CodingKeys: String, CodingKey {
    case accounts
    case days
    case indexing
    case projects
    case sessions
  }

  public init(from decoder: any Decoder) throws {
    let box = try decoder.container(keyedBy: CodingKeys.self)
    accounts = try box.decode([AccountUsage].self, forKey: .accounts)
    days = try box.decode(Int.self, forKey: .days)
    indexing = try box.decode(Bool.self, forKey: .indexing)
    projects = try box.decodeIfPresent([ProjectUsage].self, forKey: .projects) ?? []
    sessions = try box.decode([SessionUsage].self, forKey: .sessions)
  }
}

public enum UsageSource: String, Codable, Hashable, Sendable, CaseIterable {
  case transcript
  case statusline
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

/// Service choisi. Sa clé ne se relit jamais.
public struct Voice: Codable, Hashable, Sendable {
  public var hasKey: Bool
  /// Langue parlée, sur deux lettres. Absente : le service la devine.
  public var language: String?
  public var model: String?
  public var service: VoiceService
  /// Adresse complète appelée par l'agent.
  public var url: String

  public init(hasKey: Bool, language: String? = nil, model: String? = nil, service: VoiceService, url: String) {
    self.hasKey = hasKey
    self.language = language
    self.model = model
    self.service = service
    self.url = url
  }

  enum CodingKeys: String, CodingKey {
    case hasKey = "has_key"
    case language
    case model
    case service
    case url
  }
}

public enum VoiceService: String, Codable, Hashable, Sendable, CaseIterable {
  case openai
  case groq
  case wispr
  case own
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public struct VoiceStatus: Codable, Hashable, Sendable {
  public var voice: Voice?

  public init(voice: Voice? = nil) {
    self.voice = voice
  }
}

public enum Weekday: String, Codable, Hashable, Sendable, CaseIterable {
  case monday
  case tuesday
  case wednesday
  case thursday
  case friday
  case saturday
  case sunday
  /// Valeur d'un agent plus récent.
  case unknown

  public init(from decoder: any Decoder) throws {
    self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
  }
}

public struct Worktree: Codable, Hashable, Sendable {
  public var branch: String?
  public var head: String?
  public var main: Bool
  public var path: String

  public init(branch: String? = nil, head: String? = nil, main: Bool, path: String) {
    self.branch = branch
    self.head = head
    self.main = main
    self.path = path
  }
}
