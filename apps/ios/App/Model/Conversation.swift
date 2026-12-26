import RelayKit
import SwiftUI

/// Une conversation suivie en direct.
@Observable final class Conversation {
  struct Outgoing: Identifiable, Hashable {
    let id = UUID()
    var text: String
    var images = 0
    /// Dernier message de l'utilisateur connu au moment de l'envoi.
    var after: Int
  }

  let session: String
  private(set) var chat: Chat?
  private(set) var passages: [Passage] = []
  private(set) var failure: Failure?
  /// Envoyés, pas encore repris par l'outil.
  private(set) var outgoing: [Outgoing] = []
  private(set) var commands: [ChatCommand]?
  /// Demandes à la suite. Absentes si l'agent est trop ancien pour les garder.
  private(set) var queue: Queue?
  /// États gardés avant chaque demande, pour proposer le retour sur la demande elle-même.
  private(set) var points: [RestorePoint] = []
  /// Images jointes au prochain message.
  private(set) var pictures: [Picture] = []
  var draft: String { didSet { Vault.shared.set(draft.isEmpty ? nil : draft, forKey: "draft.\(session)") } }

  /// Affichée, ou en attente d'une réponse : elle se relit à chaque changement.
  var isWatched: Bool { watchers > 0 || chat?.requests.isEmpty == false }
  @ObservationIgnored private var watchers = 0
  @ObservationIgnored private var isReading = false
  @ObservationIgnored private var again = false
  /// Images des demandes à la suite, pour les retrouver si on les modifie.
  @ObservationIgnored private var kept: [String: Picture] = [:]
  @ObservationIgnored private let api: RelayAPI
  @ObservationIgnored private let changed: () -> Void

  init(_ session: String, api: RelayAPI, changed: @escaping () -> Void) {
    (self.session, self.api, self.changed) = (session, api, changed)
    draft = Vault.shared.string(forKey: "draft.\(session)") ?? ""
  }

  func watch() async {
    watchers += 1
    await read()
  }
  func leave() { watchers = max(0, watchers - 1) }

  /// Les événements arrivent plus vite que les réponses : une lecture va à son terme, une seule autre
  /// rattrape le reste.
  func read() async {
    guard !isReading else {
      again = true
      return
    }
    isReading = true
    defer { isReading = false }
    repeat {
      again = false
      do {
        let known = chat
        let next = try await api.chat(session, after: known)
        adopt(known.map { $0.merged(with: next) } ?? next)
        failure = nil
      } catch is CancellationError {
        return
      } catch {
        failure = error as? Failure ?? .offline
        return
      }
    } while again
    if queue?.items.isEmpty == false { await readQueue() }
  }

  /// Un agent plus ancien n'en garde pas : la liste reste vide.
  func readPoints() async { if let found = try? await api.points(session) { points = found.items } }

  func readQueue() async {
    do { queue = try await api.queue(session) } catch let error as Failure where error.code == "route_not_found" || error.code == "not_found" { queue = nil } catch {}
  }

  private func adopt(_ next: Chat) {
    let seen = next.lastUserOrder
    let hadRequests = chat?.requests
    if chat?.items != next.items { passages = Passage.group(next.items) }
    chat = next
    outgoing.removeAll { seen > $0.after }
    if hadRequests != next.requests { changed() }
  }

  func earlier() async throws {
    guard let known = chat, known.hasEarlier, let first = known.items.first?.order else { return }
    let past = try await api.chat(session, before: first)
    if let now = chat { adopt(now.preceded(by: past)) }
  }

  func send(_ text: String) async throws {
    let joined = pictures
    pictures = []
    try await deliver(text, joined)
  }

  /// Un envoi manqué rend ses images au champ.
  private func deliver(_ text: String, _ joined: [Picture]) async throws {
    let message = Outgoing(text: text, images: joined.count, after: chat?.lastUserOrder ?? -1)
    outgoing.append(message)
    do { try await api.say(session, text, images: joined.compactMap(\.saved)) } catch {
      outgoing.removeAll { $0.id == message.id }
      pictures = joined + pictures
      throw error
    }
  }

  // MARK: À la suite

  /// L'agent l'enverra quand l'outil aura fini, iPhone éteint ou non.
  func enqueue(_ text: String, resume: Bool = false) async throws {
    let joined = resume ? [] : pictures
    if !resume { pictures = [] }
    for picture in joined { if let id = picture.saved { kept[id] = picture } }
    do { queue = try await api.enqueue(session, AddToQueue(images: joined.compactMap(\.saved), resume: resume, text: text)) } catch {
      pictures = joined + pictures
      throw error
    }
  }

  func pause(_ paused: Bool) async throws { queue = try await api.pauseQueue(session, paused) }
  func unqueue(_ item: QueuedMessage) async throws { queue = try await api.unqueue(session, item.id) }

  /// Revient dans le champ. Retirée d'abord : partie entre-temps, elle ne doit pas revenir.
  func edit(_ item: QueuedMessage) async throws {
    try await unqueue(item)
    draft = [item.text, draft].filter { !$0.isEmpty }.joined(separator: "\n\n")
    pictures = pictures(of: item) + pictures
  }

  func sendNow(_ item: QueuedMessage) async throws {
    try await unqueue(item)
    do { try await deliver(item.text, pictures(of: item)) } catch {
      if draft.isEmpty { draft = item.text }
      throw error
    }
  }

  private func pictures(of item: QueuedMessage) -> [Picture] {
    item.images.map { id in
      // Jointe depuis un autre appareil, elle n'a pas de vignette ici.
      kept[id] ?? Picture(thumb: UIImage(systemName: "photo") ?? UIImage(), saved: id)
    }
  }

  /// La vignette s'affiche tout de suite, l'envoi suit : écrire le message laisse le temps à l'image d'arriver.
  func attach(_ data: Data) async throws {
    let ready = try await PictureFile.prepare(data)
    guard pictures.count < Picture.most else { throw Failure("too_many_images") }
    let picture = Picture(thumb: ready.thumb)
    pictures.append(picture)
    Task {
      let saved = await AppModel.shared.attempt { try await api.add(image: ready.data, to: session) }
      guard let index = pictures.firstIndex(where: { $0.id == picture.id }) else { return }
      if let saved { pictures[index].saved = saved.id } else { pictures.remove(at: index) }
    }
  }

  /// Une capture annotée part tout de suite, sans emporter le brouillon ni les images en cours. Faux quand
  /// une question attend sa réponse : la capture et son texte rejoignent alors le champ.
  func show(_ image: Data, saying text: String) async throws -> Bool {
    let ready = try await PictureFile.prepare(image)
    let saved = try await api.add(image: ready.data, to: session)
    // Depuis la page du projet, la conversation n'a pas encore été lue : la bulle en attente s'y repère.
    if chat == nil { await read() }
    let message = Outgoing(text: text, images: 1, after: chat?.lastUserOrder ?? -1)
    outgoing.append(message)
    do {
      try await api.say(session, text, images: [saved.id])
      return true
    } catch {
      outgoing.removeAll { $0.id == message.id }
      guard (error as? Failure)?.code == "request_pending", pictures.count < Picture.most else { throw error }
      pictures.append(Picture(thumb: ready.thumb, saved: saved.id))
      draft = [draft, text].filter { !$0.isEmpty }.joined(separator: "\n\n")
      return false
    }
  }

  func detach(_ id: Picture.ID) { pictures.removeAll { $0.id == id } }

  /// Première demande d'une session neuve : l'outil met quelques secondes à démarrer.
  func open(with text: String) {
    let message = Outgoing(text: text, after: -1)
    outgoing.append(message)
    Task {
      for _ in 0..<40 {
        await read()
        if chat?.state == .ready {
          do { return try await api.say(session, text) } catch let error as Failure where error.code != "session_starting" && error.code != "chat_not_ready" { break } catch {}
        } else if let state = chat?.state, state != .starting { break }
        try? await Task.sleep(for: .milliseconds(700))
      }
      // Rien n'est perdu : le message revient dans le champ.
      outgoing.removeAll { $0.id == message.id }
      if draft.isEmpty { draft = text }
      await AppModel.shared.attempt { throw Failure("session_starting") }
    }
  }

  func interrupt() async throws { try await api.interrupt(session) }

  func reply(_ request: String, _ reply: ChatReply) async throws {
    do { try await api.reply(session, request: request, reply) } catch let failure as Failure where failure.code == "request_closed" {
      settle(request)
      throw failure
    }
    settle(request)
    Task { await read() }
  }

  /// La demande part tout de suite ; la lecture suivante confirme.
  private func settle(_ request: String) {
    guard var now = chat else { return }
    now.requests.removeAll { $0.id == request }
    adopt(now)
  }

  func loadCommands() async {
    if commands == nil { commands = try? await api.commands(session) }
  }
}
