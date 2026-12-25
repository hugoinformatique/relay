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
  /// Images jointes au prochain message.
  private(set) var pictures: [Picture] = []
  var draft: String { didSet { Vault.shared.set(draft.isEmpty ? nil : draft, forKey: "draft.\(session)") } }

  /// Affichée, ou en attente d'une réponse : elle se relit à chaque changement.
  var isWatched: Bool { watchers > 0 || chat?.requests.isEmpty == false }
  @ObservationIgnored private var watchers = 0
  @ObservationIgnored private var isReading = false
  @ObservationIgnored private var again = false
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
    let message = Outgoing(text: text, images: joined.count, after: chat?.lastUserOrder ?? -1)
    pictures = []
    outgoing.append(message)
    do { try await api.say(session, text, images: joined.compactMap(\.saved)) } catch {
      outgoing.removeAll { $0.id == message.id }
      pictures = joined + pictures
      throw error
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
