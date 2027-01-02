import ActivityKit
import AppIntents
import MerjaKit
import SwiftUI
import WidgetKit

/// La Dynamic Island et l'écran verrouillé. Une demande passe toujours devant le reste, et se règle ici.
/// Dépliée, l'île coupe tout ce qui dépasse 160 points : le nom tient à côté de la caméra, le bas a le reste.
struct AgentsActivity: Widget {
  var body: some WidgetConfiguration {
    ActivityConfiguration(for: AgentsAttributes.self) { context in
      LockScreen(link: context.attributes.link, state: context.state, isStale: context.isStale)
        // Ardoise dans tous les cas : sur un fond d'écran quelconque, le texte garde son contraste.
        .environment(\.colorScheme, .dark)
        .inTongue()
        .activityBackgroundTint(Color(red: 0.07, green: 0.095, blue: 0.125).opacity(0.88))
        .activitySystemActionForegroundColor(Color(red: 0.65, green: 0.765, blue: 0.87))
    } dynamicIsland: { context in
      let state = context.state
      let live = state.live
      let link = context.attributes.link
      let lead = live?.leading
      return DynamicIsland {
        DynamicIslandExpandedRegion(.leading, priority: 1) {
          HStack(spacing: 7) {
            DropMark(mood: live?.mood ?? .unknown, count: live?.working ?? 0, size: 28)
            Text(lead?.name ?? "Merja").font(.caption.weight(.semibold)).lineLimit(2).minimumScaleFactor(0.85)
          }
          .frame(height: 34).padding(.leading, 4)
        }
        DynamicIslandExpandedRegion(.trailing) {
          if let lead { Gauge(line: lead).frame(height: 34).padding(.trailing, 4) }
        }
        DynamicIslandExpandedRegion(.bottom) {
          Group {
            if let live, let ask = live.ask { AskPanel(link: link, ask: ask, reply: state.reply) } else if let live {
              VStack(alignment: .leading, spacing: 6) {
                Text(live.caption).font(.subheadline.weight(.medium)).lineLimit(1).truncationMode(.middle)
                Lines(live: live, link: link, limit: live.leading?.tasks == nil ? 2 : 1, countsRest: false)
              }
            } else { Text(state.trouble ?? "").font(.subheadline).foregroundStyle(.secondary).lineLimit(2) }
          }
          .frame(maxWidth: .infinity, alignment: .leading)
          .padding(.horizontal, 4).padding(.top, 2)
          .inTongue()
        }
      } compactLeading: {
        DropMark(mood: live?.mood ?? .unknown, count: live?.working ?? 0, size: 22).padding(.leading, 2)
      } compactTrailing: {
        CompactTrailing(live: live, reply: state.reply)
      } minimal: {
        DropMark(mood: live?.mood ?? .unknown, count: live?.working ?? 0, size: 22)
      }
      .keylineTint(live?.mood.tint ?? .secondary)
      .widgetURL(live.map { $0.place(link).url })
    }
    // Aussi sur l'Apple Watch et CarPlay, en petit.
    .supplementalActivityFamilies([.small])
  }
}

nonisolated extension Live {
  /// L'humeur du serveur entier : ce qui presse le plus.
  var mood: LiveMood {
    if waiting > 0 { return .asking }
    if working > 0 { return .working }
    return lines.first?.mood ?? .unknown
  }

  /// Sous le nom de la session : ce qu'elle fait, ou où elle est.
  var caption: String {
    guard let line = leading else { return headline }
    if ask != nil { return Format.joined([line.toolName, line.folder].compactMap(\.self)) }
    if line.mood == .working { return line.step?.sentence ?? line.folder ?? line.toolName }
    return line.mood == .limited ? tr("Limite du compte atteinte") : line.workedMs.map { tr("Terminé en \(Format.lasting(ms: $0))") } ?? tr("Terminé")
  }

  func place(_ link: String) -> Place { leading.map { .session(server: link, id: $0.session) } ?? .server(link) }
}

/// À droite de la caméra : l'avancement quand il est connu, sinon le temps passé.
private struct CompactTrailing: View {
  var live: Live?
  var reply: AgentsAttributes.Reply?

  var body: some View {
    if case .sending = reply {
      Image(systemName: "arrow.up").font(.system(size: 13, weight: .bold)).foregroundStyle(Ink.water)
    } else if let ask = live?.ask {
      Image(systemName: ask.content.symbol).font(.system(size: 14, weight: .semibold)).foregroundStyle(Ink.warn)
    } else if let line = live?.leading {
      if let tasks = line.tasks, line.mood == .working {
        Text(verbatim: "\(tasks.done)/\(tasks.total)").font(.system(size: 14, weight: .semibold, design: .rounded)).monospacedDigit()
          .contentTransition(.numericText()).foregroundStyle(Ink.water)
      } else if line.mood == .working {
        Elapsed(since: line.sinceMs).font(.system(size: 14, weight: .semibold, design: .rounded)).foregroundStyle(Ink.water).frame(maxWidth: 46)
      } else {
        Image(systemName: line.mood == .limited ? "gauge.with.dots.needle.100percent" : "checkmark")
          .font(.system(size: 14, weight: .semibold)).foregroundStyle(line.mood.tint)
      }
    }
  }
}

/// Le temps passe tout seul : aucun envoi n'est nécessaire pour le faire avancer.
struct Elapsed: View {
  var since: Int
  var body: some View {
    Text(Format.date(ms: since), style: .timer).environment(\.locale, Tongue.current.locale).monospacedDigit().multilineTextAlignment(.trailing).lineLimit(1)
  }
}

/// Avancement des tâches, ou durée.
private struct Gauge: View {
  var line: LiveLine

  var body: some View {
    if line.mood == .working, let tasks = line.tasks, tasks.total > 0 {
      ZStack {
        Circle().stroke(.quaternary, lineWidth: 4)
        Circle().trim(from: 0, to: Double(tasks.done) / Double(tasks.total))
          .stroke(Ink.water, style: StrokeStyle(lineWidth: 4, lineCap: .round)).rotationEffect(.degrees(-90))
        Text(verbatim: "\(tasks.done)").font(.system(size: 13, weight: .bold, design: .rounded)).monospacedDigit().contentTransition(.numericText())
      }
      .frame(width: 32, height: 32)
      .accessibilityElement(children: .ignore)
      .accessibilityLabel(tr("\(tasks.done) tâches faites sur \(tasks.total)"))
    } else if line.mood == .working || line.mood == .asking {
      Elapsed(since: line.sinceMs).font(.subheadline.weight(.semibold)).foregroundStyle(line.mood.tint).frame(maxWidth: 62, alignment: .trailing)
    }
  }
}

/// Une demande et ses réponses. L'île et l'écran verrouillé ont la même hauteur : la même mise en page.
private struct AskPanel: View {
  var link: String
  var ask: LiveAsk
  var reply: AgentsAttributes.Reply?

  var body: some View {
    let answers = ask.replies(on: .island, guarded: Choice.asksFace)
    VStack(alignment: .leading, spacing: 8) {
      VStack(alignment: .leading, spacing: 2) {
        HStack(spacing: 6) {
          Text(ask.content.title).lineLimit(ask.content.subject != nil || answers.buttons.count > 2 ? 1 : 2).minimumScaleFactor(0.85)
          Spacer(minLength: 0)
          if case .approval(let content) = ask.content {
            if let added = content.added, added > 0 { Text("+\(added)").font(.caption.weight(.semibold)).monospacedDigit().foregroundStyle(Ink.ok) }
            if let removed = content.removed, removed > 0 { Text("−\(removed)").font(.caption.weight(.semibold)).monospacedDigit().foregroundStyle(Ink.danger) }
          }
        }
        .font(.subheadline.weight(.semibold))
        if case .failed(let why) = reply { Text(why).font(.caption).foregroundStyle(Ink.danger).lineLimit(1) } else if let subject = ask.content.subject {
          Text(subject).font(.caption.monospaced()).foregroundStyle(.secondary).lineLimit(2).truncationMode(.middle)
        }
      }
      .frame(maxWidth: .infinity, alignment: .leading)
      if case .sending(let label) = reply {
        Label(tr("\(label), envoi en cours"), systemImage: "arrow.up").font(.footnote.weight(.semibold)).foregroundStyle(.secondary)
          .frame(maxWidth: .infinity, minHeight: 34).transition(.blurReplace)
      } else { footer(answers) }
    }
    .dynamicTypeSize(...DynamicTypeSize.large)
  }

  private func footer(_ answers: (buttons: [QuickReply], mustRead: Bool)) -> some View {
    // Le plus prudent à gauche, la réponse principale sous le pouce droit.
    let ordered = ask.content.choices.isEmpty ? answers.buttons : answers.buttons.reversed()
    let count = ordered.count + (answers.mustRead ? 1 : 0)
    return LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 8), count: min(2, max(1, count))), spacing: 6) {
      ForEach(ordered) { reply in
        Button(intent: AnswerIntent(link: link, ask: ask, reply: reply)) { Pill(text: reply.label, strong: reply.allows) }.buttonStyle(.plain)
      }
      if answers.mustRead {
        Link(destination: Place.session(server: link, id: ask.session).url) { Pill(text: tr("Lire et répondre"), strong: true) }
      }
    }
  }
}

/// Le bouton de l'île, de l'écran verrouillé et des widgets.
struct Pill: View {
  var text: String
  var strong: Bool

  var body: some View {
    Text(text).font(.footnote.weight(.semibold)).lineLimit(1).minimumScaleFactor(0.8)
      .foregroundStyle(strong ? Ink.card : .primary)
      .frame(maxWidth: .infinity, minHeight: 34)
      .padding(.horizontal, 10)
      .background(strong ? AnyShapeStyle(Ink.accent) : AnyShapeStyle(.quaternary), in: .capsule)
      .contentShape(.capsule)
  }
}

/// Les agents au travail, un par ligne.
private struct Lines: View {
  var live: Live
  var link: String
  var limit: Int
  /// L'île n'a pas la hauteur pour le dire.
  var countsRest = true

  var body: some View {
    VStack(alignment: .leading, spacing: 7) {
      if let tasks = live.leading?.tasks, live.leading?.mood == .working { Progress(tasks: tasks) }
      ForEach(live.lines.dropFirst(live.leading == nil ? 0 : 1).prefix(limit), id: \.session) { line in
        Link(destination: Place.session(server: link, id: line.session).url) { Row(line: line) }
      }
      let hidden = max(0, live.lines.count - 1 - limit) + live.more
      if hidden > 0, countsRest { Text(tr(hidden, one: "Et \(hidden)\u{a0}autre session", many: "Et \(hidden)\u{a0}autres sessions")).font(.caption2).foregroundStyle(.secondary) }
    }
    .frame(maxWidth: .infinity, alignment: .leading)
  }

  struct Row: View {
    var line: LiveLine
    var body: some View {
      HStack(spacing: 7) {
        DropMark(mood: line.mood, size: 15)
        Text(line.name).font(.caption.weight(.semibold)).lineLimit(1).layoutPriority(1)
        Text(line.mood == .working ? line.step?.sentence ?? "" : line.mood.words).font(.caption).foregroundStyle(.secondary).lineLimit(1).truncationMode(.middle)
        Spacer(minLength: 4)
        if line.mood == .working { Elapsed(since: line.sinceMs).font(.caption).foregroundStyle(.secondary).frame(maxWidth: 48, alignment: .trailing) }
      }
    }
  }

  struct Progress: View {
    var tasks: LiveTasks
    var body: some View {
      VStack(alignment: .leading, spacing: 4) {
        HStack(spacing: 3) {
          ForEach(0..<min(tasks.total, 12), id: \.self) { index in
            Capsule().fill(index < tasks.done * min(tasks.total, 12) / max(tasks.total, 1) ? AnyShapeStyle(Ink.water) : AnyShapeStyle(.quaternary)).frame(height: 4)
          }
        }
        if let current = tasks.current { Text(current).font(.caption).foregroundStyle(.secondary).lineLimit(1) }
      }
      .accessibilityElement(children: .combine)
    }
  }
}

private struct LockScreen: View {
  @Environment(\.activityFamily) private var family
  var link: String
  var state: AgentsAttributes.ContentState
  var isStale: Bool

  var body: some View {
    let live = state.live
    if family == .small { Small(live: live, trouble: state.trouble) } else {
      VStack(alignment: .leading, spacing: 8) {
        HStack(spacing: 10) {
          DropMark(mood: live?.mood ?? .unknown, count: live?.working ?? 0, size: 30)
          VStack(alignment: .leading, spacing: 1) {
            Text(live?.leading?.name ?? "Merja").font(.headline).lineLimit(1)
            Text(state.trouble ?? (isStale ? tr("Dernier état connu, \(Format.when(ms: state.at * 1000))") : live?.caption ?? ""))
              .font(.caption).foregroundStyle(.secondary).lineLimit(state.trouble == nil ? 1 : 2)
          }
          Spacer(minLength: 4)
          if let line = live?.leading, !isStale { Gauge(line: line) }
        }
        if let live {
          if let ask = live.ask { AskPanel(link: link, ask: ask, reply: state.reply) } else if !live.lines.isEmpty { Lines(live: live, link: link, limit: 3) }
        }
      }
      .padding(.horizontal, 16).padding(.vertical, 13)
      .dynamicTypeSize(...DynamicTypeSize.large)
      .widgetURL(live.map { $0.place(link).url })
    }
  }
}

private struct Small: View {
  var live: Live?
  var trouble: String?
  var body: some View {
    HStack(spacing: 8) {
      DropMark(mood: live?.mood ?? .unknown, count: live?.working ?? 0, size: 26)
      VStack(alignment: .leading, spacing: 0) {
        Text(live?.leading?.name ?? "Merja").font(.headline).lineLimit(1)
        Text(live?.ask?.content.title ?? live?.caption ?? trouble ?? "").font(.caption).foregroundStyle(.secondary).lineLimit(2)
      }
      Spacer(minLength: 0)
    }
    .padding(10)
  }
}

#if DEBUG
#Preview("Demande", as: .dynamicIsland(.expanded), using: AgentsAttributes(link: "demo")) { AgentsActivity() } contentStates: { Sample.asking; Sample.working }

nonisolated enum Sample {
  static let working = AgentsAttributes.ContentState(
    Live(atMs: Format.ms(.now), lines: [
      LiveLine(agents: 1, folder: "atelier-velo", kind: .claude, mood: .working, name: "Page d’accueil", session: "a", sinceMs: Format.ms(.now) - 252_000, step: LiveStep(action: .edit, text: "src/components/Horaires.astro"), tasks: LiveTasks(current: "Ajouter les horaires", done: 2, total: 5)), // fr : aperçu Xcode seulement
      LiveLine(agents: 0, folder: "facturation", kind: .codex, mood: .working, name: "Totaux de facture", session: "b", sinceMs: Format.ms(.now) - 40_000, step: LiveStep(action: .command, text: "cargo test")), // fr : aperçu Xcode seulement
    ], more: 0, server: "atelier", waiting: 0, working: 2), link: "demo")!
  static let asking = AgentsAttributes.ContentState(
    Live(ask: LiveAsk(atMs: Format.ms(.now), content: .approval(.init(action: .command, choices: [ApprovalChoice(effect: .allowOnce, id: "a"), ApprovalChoice(effect: .deny, id: "d")], partial: false, subject: "npm run build && npm test", tool: "Bash")), others: 0, request: "r", session: "a"), // fr : aperçu Xcode seulement
      atMs: Format.ms(.now), lines: [LiveLine(agents: 0, folder: "atelier-velo", kind: .claude, mood: .asking, name: "Page d’accueil", session: "a", sinceMs: Format.ms(.now) - 12_000)], more: 0, server: "atelier", waiting: 1, working: 0), link: "demo")! // fr : aperçu Xcode seulement
}
#endif
