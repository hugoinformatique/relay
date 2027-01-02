import MerjaKit
import SwiftUI
import WidgetKit

nonisolated struct AgentsEntry: TimelineEntry {
  enum State: Sendable {
    case live(Live)
    case offline
    case none
  }
  var date: Date
  var link: String
  var state: State
}

/// Lit le serveur choisi dans l'app. iOS décide du rythme ; l'app demande une relecture à chaque changement.
nonisolated struct AgentsProvider: TimelineProvider {
  func placeholder(in context: Context) -> AgentsEntry {
    AgentsEntry(date: .now, link: "", state: .live(Live(atMs: Format.ms(.now), lines: [], more: 0, server: "", waiting: 0, working: 2)))
  }

  func getSnapshot(in context: Context, completion: @escaping @Sendable (AgentsEntry) -> Void) {
    Task { completion(await Self.read()) }
  }

  func getTimeline(in context: Context, completion: @escaping @Sendable (Timeline<AgentsEntry>) -> Void) {
    Task { completion(Timeline(entries: [await Self.read()], policy: .after(.now.addingTimeInterval(15 * 60)))) }
  }

  static func read() async -> AgentsEntry {
    let link = Vault.shared.string(forKey: Choice.current) ?? ""
    // La démonstration vit dans la mémoire de l'app : le widget montre ce qu'elle a laissé.
    if link == Server.demo.id, let live = Snapshot.live { return AgentsEntry(date: .now, link: link, state: .live(live)) }
    guard let api = Access.api(link) else { return AgentsEntry(date: .now, link: link, state: .none) }
    guard let live = try? await api.live() else { return AgentsEntry(date: .now, link: link, state: .offline) }
    return AgentsEntry(date: .now, link: link, state: .live(live))
  }
}

struct AgentsWidget: Widget {
  var body: some WidgetConfiguration {
    StaticConfiguration(kind: "agents", provider: AgentsProvider()) { AgentsWidgetView(entry: $0).inTongue() }
      .configurationDisplayName("Agents") // fr : lu par iOS, traduit dans Localizable.xcstrings
      .description("Qui travaille, et ce qui attend votre réponse.") // fr : lu par iOS, traduit dans Localizable.xcstrings
      .supportedFamilies([.systemSmall, .systemMedium, .accessoryRectangular, .accessoryCircular, .accessoryInline])
  }
}

struct AgentsWidgetView: View {
  @Environment(\.widgetFamily) private var family
  var entry: AgentsEntry

  var body: some View {
    content
      .containerBackground(for: .widget) { Ink.card }
      .widgetURL(live.map { $0.place(entry.link).url } ?? Place.server(entry.link).url)
  }

  private var live: Live? { if case .live(let live) = entry.state { live } else { nil } }

  @ViewBuilder private var content: some View {
    switch family {
    case .accessoryInline: Label(live?.headline ?? tr("Serveur injoignable"), image: "merja.drops")
    case .accessoryCircular:
      ZStack {
        AccessoryWidgetBackground()
        VStack(spacing: 0) {
          (live?.mood == .asking ? Image(systemName: "questionmark") : Image("merja.drops")).font(.caption.weight(.bold))
          Text(live.map { "\($0.waiting > 0 ? $0.waiting : $0.working)" } ?? "?").font(.title3.weight(.semibold)).monospacedDigit()
        }
      }
      .widgetAccentable()
      .accessibilityElement(children: .ignore)
      .accessibilityLabel(live?.headline ?? tr("Serveur injoignable"))
    case .accessoryRectangular:
      VStack(alignment: .leading, spacing: 1) {
        Text(live?.headline ?? tr("Serveur injoignable")).font(.headline).lineLimit(1).widgetAccentable()
        if let line = live?.leading {
          Text(line.name).lineLimit(1)
          Text(live?.ask?.content.title ?? line.step?.sentence ?? line.mood.words).foregroundStyle(.secondary).lineLimit(1)
        }
      }
      .frame(maxWidth: .infinity, alignment: .leading)
    case .systemMedium: Medium(entry: entry, live: live)
    default: SmallWidget(entry: entry, live: live)
    }
  }
}

private struct SmallWidget: View {
  var entry: AgentsEntry
  var live: Live?

  var body: some View {
    VStack(alignment: .leading, spacing: 4) {
      DropMark(mood: live?.mood ?? .unknown, count: live?.working ?? 0, size: 34)
      Spacer(minLength: 0)
      Text(live?.headline ?? entry.state.words).font(.headline).lineLimit(3).minimumScaleFactor(0.85)
      if let line = live?.leading { Text(line.name).font(.footnote).foregroundStyle(Ink.soft).lineLimit(1) }
    }
    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
  }
}

private struct Medium: View {
  var entry: AgentsEntry
  var live: Live?

  var body: some View {
    VStack(alignment: .leading, spacing: 8) {
      if let live, let ask = live.ask, let line = live.leading { question(ask, line, live) } else {
        HStack(spacing: 8) {
          DropMark(mood: live?.mood ?? .unknown, count: live?.working ?? 0, size: 24)
          Text(live?.headline ?? entry.state.words).font(.headline).lineLimit(1)
        }
        ForEach(live?.lines.prefix(3) ?? [], id: \.session) { line in
          Link(destination: Place.session(server: entry.link, id: line.session).url) {
            HStack(spacing: 7) {
              DropMark(mood: line.mood, size: 15)
              Text(line.name).font(.subheadline).lineLimit(1).layoutPriority(1)
              Text(line.step?.sentence ?? line.mood.words).font(.caption).foregroundStyle(Ink.soft).lineLimit(1).truncationMode(.middle)
            }
          }
        }
        Spacer(minLength: 0)
      }
    }
    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
  }

  /// Qui demande, quoi, et la réponse sous le pouce.
  @ViewBuilder private func question(_ ask: LiveAsk, _ line: LiveLine, _ live: Live) -> some View {
    let answers = ask.replies(on: .widget, guarded: Choice.asksFace)
    HStack(spacing: 7) {
      DropMark(mood: live.mood, size: 18)
      Text(line.name).lineLimit(1)
      Spacer(minLength: 0)
      if live.waiting > 1 { Text(tr(live.waiting - 1, one: "et \(live.waiting - 1)\u{a0}autre", many: "et \(live.waiting - 1)\u{a0}autres")).fixedSize() }
    }
    .font(.footnote).foregroundStyle(Ink.soft)
    VStack(alignment: .leading, spacing: 3) {
      Text(ask.content.title).font(.headline).lineLimit(ask.content.subject == nil ? 2 : 1).minimumScaleFactor(0.8)
      if let subject = ask.content.subject { Text(subject).font(.caption.monospaced()).foregroundStyle(Ink.soft).lineLimit(1).truncationMode(.middle) }
    }
    Spacer(minLength: 0)
    HStack(spacing: 8) {
      ForEach(ask.content.choices.isEmpty ? answers.buttons : answers.buttons.reversed()) { reply in
        Button(intent: AnswerIntent(link: entry.link, ask: ask, reply: reply)) { Pill(text: reply.label, strong: reply.allows) }.buttonStyle(.plain)
      }
      if answers.mustRead {
        Link(destination: Place.session(server: entry.link, id: ask.session).url) { Pill(text: tr("Lire et répondre"), strong: true) }
      }
    }
  }
}

nonisolated extension AgentsEntry.State {
  var words: String {
    switch self {
    case .live(let live): live.headline
    case .offline: tr("Serveur injoignable")
    case .none: tr("Reliez un serveur dans Merja")
    }
  }
}
