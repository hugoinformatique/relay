import Charts
import RelayKit
import SwiftUI

struct UsageView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store

  var body: some View {
    NavigationStack {
      List {
        Loaded(value: both, failure: store.failures[.usage] ?? store.failures[.accounts], retry: read) { accounts, usage in
          let quotas = Quota.read(accounts, usage, advised: Set([ToolId.claude, .codex].compactMap { store.advice(for: $0)?.accountId }), nowMs: Format.ms(.now))
          if quotas.isEmpty { Quiet(title: "Aucun compte connecté", message: "Connectez Claude Code ou Codex depuis l’app Mac, dans Outils IA.").bare() }
          ForEach([ToolId.claude, .codex], id: \.self) { tool in
            let mine = quotas.filter { $0.tool == tool }
            if !mine.isEmpty {
              Section { ForEach(mine) { quota in AccountGauge(quota: quota, account: accounts.accounts.first { $0.id == quota.id }, why: mine.count > 1 && quota.advised ? store.advice(for: tool)?.words : nil).rowCard() } } header: { SectionTitle(tool.name) }
            }
          }
          let days = Day.read(usage)
          if days.contains(where: { $0.tokens > 0 }) { Section { Spending(days: days).padding(.vertical, 6).rowCard() } header: { SectionTitle("30 derniers jours") } }
          let projects = usage.projects.filter { $0.name != nil && $0.tokens.fresh > 0 }.sorted { $0.tokens.fresh > $1.tokens.fresh }.prefix(6)
          if let most = projects.first?.tokens.fresh, projects.count > 1 {
            Section { ForEach(Array(projects.enumerated()), id: \.offset) { _, project in Share(name: project.name ?? "", tokens: project.tokens.fresh, most: most).rowCard() } } header: { SectionTitle("Par projet") }
          }
          if usage.indexing { Text("Le serveur relit encore l’historique : ces chiffres vont monter.").font(.footnote).foregroundStyle(Ink.soft).bare() }
        }
      }
      .listStyle(.insetGrouped).page()
      .refreshable { await read() }
      .navigationTitle("Consommation")
    }
    .task { await read() }
  }

  private var both: (Accounts, Usage)? { if let accounts = store.accounts, let usage = store.usage { (accounts, usage) } else { nil } }

  private func read() async {
    async let accounts: Void = store.read(.accounts)
    async let usage: Void = store.read(.usage)
    _ = await (accounts, usage)
  }
}

extension TokenUsage {
  /// Sans les relectures du cache, qui gonflent le total sans rien dire du travail.
  var fresh: Int { input + output + cacheWrite }
}

private struct AccountGauge: View {
  var quota: Quota
  var account: Account?
  var why: String?

  var body: some View {
    VStack(alignment: .leading, spacing: 14) {
      VStack(alignment: .leading, spacing: 2) {
        HStack(alignment: .firstTextBaseline) {
          Text(account.map { $0.default ? "Principal" : $0.label } ?? quota.name).font(.title3.weight(.semibold))
          Spacer(minLength: 8)
          if let plan = account?.plan { Text(plan.capitalized).font(.subheadline).foregroundStyle(Ink.soft) }
        }
        if let why { Text("À utiliser maintenant. \(why).").font(.subheadline).foregroundStyle(Ink.accent) }
      }
      if quota.windows.isEmpty { Text("Limites encore inconnues. Elles arrivent à la prochaine réponse de l’outil.").font(.subheadline).foregroundStyle(Ink.soft) }
      ForEach(quota.windows, id: \.minutes) { Level(window: $0) }
    }
    .padding(.vertical, 8)
  }
}

private struct Day: Identifiable {
  var date: Date
  var tool: String
  var tokens: Int
  var id: String { "\(date.timeIntervalSince1970) \(tool)" }

  static func read(_ usage: Usage) -> [Day] {
    let parse = Date.ISO8601FormatStyle(timeZone: .current).year().month().day()
    var sums: [String: (Date, String, Int)] = [:]
    for account in usage.accounts {
      for day in account.daily {
        guard let date = try? parse.parse(day.date) else { continue }
        sums["\(day.date) \(account.tool.name)", default: (date, account.tool.name, 0)].2 += day.tokens.fresh
      }
    }
    return sums.values.map { Day(date: $0.0, tool: $0.1, tokens: $0.2) }.sorted { $0.date < $1.date }
  }
}

/// Ce que chaque outil a consommé par jour. Le doigt posé dessus lit une journée.
private struct Spending: View {
  var days: [Day]
  @State private var picked: Date?

  private var chosen: [Day] {
    guard let picked else { return [] }
    return days.filter { Calendar.current.isDate($0.date, inSameDayAs: picked) }
  }

  private var ticks: [Date] {
    guard let last = days.last?.date else { return [] }
    return (0..<4).compactMap { Calendar.current.date(byAdding: .day, value: -7 * $0, to: last) }
  }

  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      VStack(alignment: .leading, spacing: 0) {
        let shown = chosen.isEmpty ? days : chosen
        Text("\(Format.count(shown.reduce(0) { $0 + $1.tokens })) jetons").font(.title2.weight(.bold)).monospacedDigit().contentTransition(.numericText())
        Text(chosen.first.map { $0.date.formatted(.dateTime.weekday(.wide).day().month(.wide).locale(Locale(identifier: "fr_FR"))) } ?? "Lecture du cache non comptée").font(.subheadline).foregroundStyle(Ink.soft)
      }
      Chart(days) { day in
        BarMark(x: .value("Jour", day.date, unit: .day), y: .value("Jetons", day.tokens), width: .ratio(0.7))
          .foregroundStyle(by: .value("Outil", day.tool))
          .cornerRadius(2)
          .opacity(chosen.isEmpty || chosen.contains { $0.date == day.date } ? 1 : 0.35)
      }
      .chartForegroundStyleScale(["Claude Code": Ink.water, "Codex": Ink.ok])
      .chartXSelection(value: $picked)
      .chartXAxis {
        // Compté depuis aujourd'hui, et ancré à droite : la dernière date ne se coupe pas au bord.
        AxisMarks(values: ticks) { _ in AxisValueLabel(format: .dateTime.day().month(.abbreviated).locale(Locale(identifier: "fr_FR")), anchor: .topTrailing).foregroundStyle(Ink.soft) }
      }
      .chartYAxis {
        AxisMarks(values: .automatic(desiredCount: 3)) { value in
          AxisGridLine()
          AxisValueLabel { if let amount = value.as(Int.self) { Text(Format.count(amount)).foregroundStyle(Ink.soft) } }
        }
      }
      .chartLegend(position: .bottom, alignment: .leading)
      .frame(height: 170)
      .sensoryFeedback(.selection, trigger: chosen.first?.date)
    }
  }
}

private struct Share: View {
  var name: String
  var tokens: Int
  var most: Int

  var body: some View {
    VStack(alignment: .leading, spacing: 6) {
      HStack {
        Text(name).lineLimit(1)
        Spacer(minLength: 8)
        Text(Format.count(tokens)).monospacedDigit().foregroundStyle(Ink.soft)
      }
      GeometryReader { box in Capsule().fill(Ink.water.opacity(0.55)).frame(width: max(4, box.size.width * CGFloat(tokens) / CGFloat(max(most, 1)))) }.frame(height: 5)
    }
    .padding(.vertical, 2)
    .accessibilityElement(children: .combine)
  }
}
