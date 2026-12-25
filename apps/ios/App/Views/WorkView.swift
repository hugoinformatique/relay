import RelayKit
import SwiftUI

/// Les gestes d'un agent entre deux messages, réunis en une ligne. Dépliée, un filet les relie.
struct WorkView: View {
  var steps: [ChatItem]
  var session: String
  var agents: [ChatAgent]
  @State private var isOpen = false

  var body: some View {
    let summary = WorkSummary(steps)
    VStack(alignment: .leading, spacing: 10) {
      Button { withAnimation(.snappy) { isOpen.toggle() } } label: {
        VStack(alignment: .leading, spacing: 6) {
          HStack(spacing: 8) {
            Text(title(summary)).font(.subheadline.weight(.medium)).lineLimit(2).multilineTextAlignment(.leading).contentTransition(.opacity)
            Spacer(minLength: 8)
            if let spent = summary.spentMs, summary.running == nil, spent >= 1000 { Text(Format.lasting(ms: spent)).font(.caption).foregroundStyle(Ink.soft).monospacedDigit() }
            Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(.tertiary).rotationEffect(.degrees(isOpen ? 90 : 0))
          }
          if !summary.tasks.isEmpty, summary.running != nil { TaskBar(done: summary.tasks.count { $0.state == .done }, total: summary.tasks.count) }
          if !isOpen, !summary.files.isEmpty {
            ForEach(summary.files.prefix(3)) { file in
              HStack(spacing: 8) {
                Text(Format.name(of: file.path)).font(.footnote.monospaced()).lineLimit(1)
                Lines(added: file.added, removed: file.removed)
              }
            }
          }
        }
        .contentShape(.rect)
      }
      .buttonStyle(.plain)
      .accessibilityHint(isOpen ? "Replie les étapes" : "Montre les étapes")
      if isOpen {
        VStack(alignment: .leading, spacing: 0) {
          ForEach(Array(steps.enumerated()), id: \.element.id) { index, step in
            StepRow(step: step, isLast: index == steps.count - 1, session: session, agents: agents)
          }
        }
        .transition(.opacity.combined(with: .move(edge: .top)))
      }
    }
    .padding(14)
    .card(20)
    .clipShape(.rect(cornerRadius: 20))
  }

  private func title(_ summary: WorkSummary) -> String {
    if let running = summary.running { return running.title ?? LiveStep(action: running.action, text: running.subject).sentence }
    var words = Format.plural(summary.steps, "étape", "étapes")
    if !summary.files.isEmpty { words += ", \(Format.plural(summary.files.count, "fichier modifié", "fichiers modifiés"))" }
    if summary.failed > 0 { words += ", \(Format.plural(summary.failed, "échec", "échecs"))" }
    return words
  }
}

private struct StepRow: View {
  var step: ChatItem
  var isLast: Bool
  var session: String
  var agents: [ChatAgent]
  @State private var isOpen = false

  var body: some View {
    HStack(alignment: .top, spacing: 12) {
      VStack(spacing: 4) {
        Image(systemName: symbol).font(.caption.weight(.semibold)).foregroundStyle(tint).frame(width: 26, height: 26).background(Ink.sunken, in: .circle)
        if !isLast { Capsule().fill(.quaternary).frame(width: 2).frame(maxHeight: .infinity) }
      }
      .accessibilityHidden(true)
      VStack(alignment: .leading, spacing: 8) {
        Button { withAnimation(.snappy) { isOpen.toggle() } } label: {
          VStack(alignment: .leading, spacing: 1) {
            HStack(spacing: 6) {
              Text(title).font(.subheadline.weight(.medium)).lineLimit(2)
              if case .tool(let tool) = step.content, let state = words(tool.state) { Text(state).font(.caption).foregroundStyle(tint) }
            }
            if case .tool(let tool) = step.content, let subject = tool.subject { Text(subject).font(.footnote.monospaced()).foregroundStyle(Ink.soft).lineLimit(isOpen ? nil : 1).truncationMode(.middle) }
          }
          .frame(maxWidth: .infinity, alignment: .leading)
          .frame(minHeight: 26)
          .contentShape(.rect)
        }
        .buttonStyle(.plain).disabled(!hasDetail)
        if isOpen { detail }
      }
      .padding(.bottom, isLast ? 0 : 14)
    }
    .fixedSize(horizontal: false, vertical: true)
  }

  private var symbol: String {
    if case .tool(let tool) = step.content { return tool.action.symbol }
    return "brain"
  }

  private var tint: Color {
    guard case .tool(let tool) = step.content else { return .secondary }
    return switch tool.state {
    case .running: Ink.water
    case .failed: Ink.danger
    case .denied, .stopped: Ink.warn
    case .done, .unknown: .secondary
    }
  }

  private var title: String {
    guard case .tool(let tool) = step.content else { return "Réflexion" }
    return tool.title ?? tool.action.noun
  }

  private func words(_ state: ToolState) -> String? {
    switch state {
    case .running: "en cours"
    case .failed: "échec"
    case .denied: "refusé"
    case .stopped: "interrompu"
    case .done, .unknown: nil
    }
  }

  private var hasDetail: Bool {
    switch step.content {
    case .reasoning: true
    case .tool(let tool): !tool.files.isEmpty || !tool.tasks.isEmpty || !tool.answers.isEmpty || tool.output?.isEmpty == false || tool.agentId != nil || tool.subject != nil
    default: false
    }
  }

  @ViewBuilder private var detail: some View {
    switch step.content {
    case .reasoning(let thought): MarkdownView(text: thought.text, size: .note).foregroundStyle(Ink.soft)
    case .tool(let tool):
      if let agent = tool.agentId {
        NavigationLink("Voir sa conversation", value: Route.subagent(session: session, id: agent, name: agents.first { $0.id == agent }?.title ?? tool.title ?? "Sous-agent")).font(.subheadline)
      }
      ForEach(tool.files, id: \.path) { file in
        VStack(alignment: .leading, spacing: 6) {
          HStack { Text(Format.name(of: file.path)).font(.footnote.weight(.medium)); Lines(added: file.added, removed: file.removed) }
          if !file.patch.isEmpty { DiffView(patch: file.patch) }
        }
      }
      ForEach(Array(tool.tasks.enumerated()), id: \.offset) { _, task in
        Label(task.label, systemImage: task.state == .done ? "checkmark.circle.fill" : task.state == .active ? "circle.dotted" : "circle")
          .font(.footnote).foregroundStyle(task.state == .done ? .secondary : .primary)
      }
      ForEach(Array(tool.answers.enumerated()), id: \.offset) { _, given in
        VStack(alignment: .leading, spacing: 1) {
          Text(given.question).font(.footnote).foregroundStyle(Ink.soft)
          Text(given.answers.isEmpty ? "Sans réponse" : given.answers.joined(separator: ", ")).font(.footnote.weight(.medium))
        }
      }
      if let output = tool.output, !output.isEmpty {
        ScrollView(.horizontal, showsIndicators: false) { Text(output).font(.caption.monospaced()).textSelection(.enabled).padding(10) }
          .frame(maxHeight: 260).background(Ink.sunken, in: .rect(cornerRadius: 12))
        if tool.outputTruncated { Text("Suite visible dans le terminal").font(.caption).foregroundStyle(Ink.soft) }
      }
    default: EmptyView()
    }
  }
}
