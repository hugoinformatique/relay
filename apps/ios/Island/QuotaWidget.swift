import MerjaKit
import SwiftUI
import WidgetKit

nonisolated struct QuotaEntry: TimelineEntry {
  var date: Date
  var link: String
  var quotas: [Quota]
}

nonisolated struct QuotaProvider: TimelineProvider {
  func placeholder(in context: Context) -> QuotaEntry { QuotaEntry(date: .now, link: "", quotas: []) }

  func getSnapshot(in context: Context, completion: @escaping @Sendable (QuotaEntry) -> Void) { Task { completion(await Self.read()) } }

  func getTimeline(in context: Context, completion: @escaping @Sendable (Timeline<QuotaEntry>) -> Void) {
    Task { completion(Timeline(entries: [await Self.read()], policy: .after(.now.addingTimeInterval(20 * 60)))) }
  }

  static func read() async -> QuotaEntry {
    let link = Vault.shared.string(forKey: Choice.current) ?? ""
    let known = Snapshot.quotas
    guard link != Server.demo.id, let api = Access.api(link) else { return QuotaEntry(date: .now, link: link, quotas: known) }
    guard let accounts = try? await api.accounts(), let usage = try? await api.usage(days: 7) else { return QuotaEntry(date: .now, link: link, quotas: known) }
    let advised = Set(known.filter(\.advised).map(\.id))
    return QuotaEntry(date: .now, link: link, quotas: Quota.read(accounts, usage, advised: advised, nowMs: Format.ms(.now)))
  }
}

struct QuotaWidget: Widget {
  var body: some WidgetConfiguration {
    StaticConfiguration(kind: "quota", provider: QuotaProvider()) { QuotaWidgetView(entry: $0).inTongue() }
      .configurationDisplayName("Limites") // fr : lu par iOS, traduit dans Localizable.xcstrings
      .description("Ce qui reste à vos comptes Claude et Codex.") // fr : lu par iOS, traduit dans Localizable.xcstrings
      .supportedFamilies([.systemSmall, .systemMedium, .accessoryCircular, .accessoryRectangular])
  }
}

struct QuotaWidgetView: View {
  @Environment(\.widgetFamily) private var family
  var entry: QuotaEntry

  var body: some View {
    content.containerBackground(for: .widget) { Ink.card }.widgetURL(Place.usage(entry.link).url)
  }

  /// Le compte conseillé d'abord : c'est lui qui servira.
  private var measured: [Quota] {
    let known = entry.quotas.filter { !$0.windows.isEmpty }
    return known.filter(\.advised) + known.filter { !$0.advised }
  }

  @ViewBuilder private var content: some View {
    if let first = measured.first, let tightest = first.tightest {
      switch family {
      case .accessoryCircular:
        SwiftUI.Gauge(value: tightest.rest, in: 0...100) { Text(tightest.short) } currentValueLabel: { Text(verbatim: "\(Int(tightest.rest.rounded()))") }
          .gaugeStyle(.accessoryCircular)
          .accessibilityLabel(tr("Reste \(Format.percent(tightest.rest)) à \(first.name) sur \(tightest.name)"))
      case .accessoryRectangular:
        VStack(alignment: .leading, spacing: 2) {
          Text(first.name).font(.headline).lineLimit(1).widgetAccentable()
          ForEach(first.windows, id: \.minutes) { Text(tr("\($0.short) : reste \(Format.percent($0.rest))")) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
      default:
        Group {
          if measured.count == 1 { One(quota: first, isWide: family == .systemMedium) } else {
            // De grands caractères laissent moins de place : un compte de moins, jamais une ligne coupée.
            ViewThatFits(in: .vertical) {
              ForEach([3, 2, 1], id: \.self) { Several(quotas: Array(measured.prefix($0)), isWide: family == .systemMedium) }
            }
          }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
      }
    } else {
      Text(tr("Aucune limite connue")).font(.subheadline).foregroundStyle(Ink.soft)
    }
  }
}

/// Un seul compte : ses deux fenêtres en grand, avec l'heure où elles se renouvellent.
private struct One: View {
  var quota: Quota
  var isWide: Bool

  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      Text(quota.name).font(.headline).lineLimit(1)
      Spacer(minLength: 8)
      let stack = isWide ? AnyLayout(HStackLayout(alignment: .top, spacing: 18)) : AnyLayout(VStackLayout(spacing: 10))
      stack {
        ForEach(quota.windows, id: \.minutes) { window in
          VStack(alignment: .leading, spacing: 5) {
            if isWide {
              Text(Format.percent(window.rest)).font(.title.weight(.semibold)).monospacedDigit()
              Text(tr("restent sur \(window.name)")).font(.footnote).foregroundStyle(Ink.soft).lineLimit(1).minimumScaleFactor(0.8)
            } else { Figures(label: window.name, window: window) }
            Bar(window: window)
            if isWide, let reset = window.resetsAtMs {
              Text(tr("Se renouvelle \(Format.when(ms: reset))")).font(.caption).foregroundStyle(Ink.soft).lineLimit(1).minimumScaleFactor(0.8)
            }
          }
          .frame(maxWidth: .infinity, alignment: .leading)
          .accessibilityElement(children: .ignore)
          .accessibilityLabel(window.spoken)
        }
      }
    }
  }
}

/// Plusieurs comptes : une ligne chacun. En petit, la fenêtre la plus entamée suffit.
private struct Several: View {
  var quotas: [Quota]
  var isWide: Bool

  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      ForEach(quotas) { quota in
        if quota.id != quotas.first?.id { Spacer(minLength: 7) }
        if isWide {
          HStack(spacing: 16) {
            VStack(alignment: .leading, spacing: 1) {
              Text(quota.name).font(.subheadline.weight(.semibold))
              if quota.name != quota.tool.name { Text(quota.tool.name).font(.caption2).foregroundStyle(Ink.soft) }
            }
            .lineLimit(1).minimumScaleFactor(0.8).frame(width: 84, alignment: .leading)
            ForEach(quota.windows, id: \.minutes) { Meter(label: $0.short, window: $0) }
          }
        } else if let tightest = quota.tightest { Meter(label: quota.name, window: tightest) }
      }
    }
  }
}

private struct Meter: View {
  var label: String
  var window: Quota.Window

  var body: some View {
    VStack(alignment: .leading, spacing: 4) {
      Figures(label: label, window: window)
      Bar(window: window)
    }
    .accessibilityElement(children: .ignore)
    .accessibilityLabel(tr("\(label) : \(window.spoken)"))
  }
}

private struct Figures: View {
  var label: String
  var window: Quota.Window

  var body: some View {
    HStack(alignment: .firstTextBaseline, spacing: 4) {
      Text(label).lineLimit(1).minimumScaleFactor(0.8)
      Spacer(minLength: 2)
      Text(Format.percent(window.rest)).fontWeight(.semibold).monospacedDigit().fixedSize()
    }
    .font(.footnote)
  }
}

private struct Bar: View {
  var window: Quota.Window

  var body: some View {
    GeometryReader { box in
      Capsule().fill(Ink.sunken).overlay(alignment: .leading) {
        Capsule().fill(window.rest < 10 ? Ink.danger : window.rest < 25 ? Ink.warn : Ink.water).frame(width: max(6, box.size.width * window.rest / 100))
      }
    }
    .frame(height: 6)
  }
}

nonisolated extension Quota.Window {
  fileprivate var spoken: String { tr("reste \(Format.percent(rest)) sur \(name)") }
}
