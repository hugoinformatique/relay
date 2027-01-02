import MerjaKit
import SwiftUI

/// Deux gouttes qui se cherchent et se rejoignent : cet agent travaille en ce moment. C'est la seule
/// chose qui bouge toute seule dans l'app.
struct LivingDrop: View {
  @Environment(\.accessibilityReduceMotion) private var still
  @Environment(\.scenePhase) private var phase
  var size: CGFloat = 26

  var body: some View {
    if still { DropMark(mood: .working, size: size) } else {
      TimelineView(.animation(minimumInterval: 1 / 30, paused: phase != .active)) { time in
        let at = time.date.timeIntervalSinceReferenceDate
        LogoInk().mask { Canvas { context, box in
          context.addFilter(.alphaThreshold(min: 0.5, color: .black))
          context.addFilter(.blur(radius: box.width * 0.09))
          context.drawLayer { layer in
            let middle = CGPoint(x: box.width / 2, y: box.height / 2)
            func drop(_ radius: CGFloat, _ angle: Double, _ reach: CGFloat) {
              let center = CGPoint(x: middle.x + cos(angle) * reach, y: middle.y + sin(angle) * reach)
              layer.fill(Path(ellipseIn: CGRect(x: center.x - radius, y: center.y - radius, width: radius * 2, height: radius * 2)), with: .color(.black))
            }
            let sway = sin(at * 1.7)
            drop(box.width * 0.25, at * 1.1, box.width * 0.07)
            drop(box.width * 0.15, at * 1.1 + .pi + sway * 0.5, box.width * (0.24 + 0.07 * sway))
          }
        } }
      }
      .frame(width: size, height: size)
      .accessibilityHidden(true)
    }
  }
}

struct SessionMark: View {
  var mood: LiveMood
  var size: CGFloat = 26
  var body: some View {
    ZStack { if mood == .working { LivingDrop(size: size) } else { DropMark(mood: mood, size: size * 0.86) } }
      .frame(width: size, height: size)
      .animation(.snappy, value: mood)
  }
}

extension View {
  /// Une surface se reconnaît à sa densité, jamais à un contour.
  func card(_ radius: CGFloat = 22) -> some View { background(Ink.card, in: .rect(cornerRadius: radius)) }

  func rowCard() -> some View {
    listRowBackground(Ink.card).listRowSeparatorTint(.primary.opacity(0.08))
  }

  func bare(_ insets: EdgeInsets = EdgeInsets(top: 6, leading: 16, bottom: 6, trailing: 16)) -> some View {
    listRowInsets(insets).listRowBackground(Color.clear).listRowSeparator(.hidden)
  }

  /// Le bouton principal. En sombre, l'accent est trop clair pour porter du texte blanc.
  func prominent() -> some View { buttonStyle(.glassProminent).tint(Ink.action) }

  /// Le même, en pleine largeur au milieu d'une liste : sans verre, dont la liste couperait le halo.
  func listButton() -> some View { buttonStyle(.borderedProminent).buttonBorderShape(.capsule).controlSize(.large).tint(Ink.action) }

  func page() -> some View { scrollContentBackground(.hidden).background(Ink.page) }
}

/// Le texte sous un groupe. Le gris d'iOS y manque de contraste.
struct Note: View {
  var text: String
  init(_ text: String) { self.text = text }
  var body: some View { Text(text).foregroundStyle(Ink.soft) }
}

extension Text {
  /// L'indication d'un champ vide.
  static func hint(_ text: String) -> Text { Text(text).foregroundStyle(Ink.soft) }
}

struct SectionTitle: View {
  var text: String
  var count: Int?
  init(_ text: String, count: Int? = nil) { (self.text, self.count) = (text, count) }

  var body: some View {
    HStack(spacing: 6) {
      Text(text)
      if let count { Text(verbatim: "\(count)").foregroundStyle(Ink.soft).monospacedDigit().contentTransition(.numericText()) }
    }
    .font(.headline)
    .foregroundStyle(Color.primary)
    .textCase(nil)
  }
}

struct FailureView: View {
  var failure: Failure
  var retry: (() async -> Void)?
  @State private var isTrying = false

  var body: some View {
    VStack(alignment: .leading, spacing: 10) {
      Text(failure.what).font(.headline)
      Text(failure.fix).font(.subheadline).foregroundStyle(Ink.soft)
      if let retry {
        Button {
          Task {
            isTrying = true
            await retry()
            isTrying = false
          }
        } label: { if isTrying { ProgressView() } else { Text(tr("Réessayer")) } }
          .buttonStyle(.bordered)
      }
      if let detail = failure.detail {
        DisclosureGroup(tr("Détail technique")) { Text(detail).font(.caption.monospaced()).latin().textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading) }
          .font(.footnote).foregroundStyle(Ink.soft)
      }
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .padding(18)
    .card()
  }
}

/// Contenu d'un écran qui se lit : attente, échec ou données.
struct Loaded<Value, Content: View>: View {
  var value: Value?
  var failure: Failure?
  var retry: () async -> Void
  @ViewBuilder var content: (Value) -> Content

  var body: some View {
    if let value { content(value) } else if let failure { FailureView(failure: failure, retry: retry).bare() } else {
      HStack { Spacer(); ProgressView().controlSize(.large); Spacer() }.padding(.vertical, 60).bare()
    }
  }
}

struct Quiet: View {
  var title: String
  var message: String
  var body: some View {
    VStack(alignment: .leading, spacing: 6) {
      Text(title).font(.headline)
      Text(message).font(.subheadline).foregroundStyle(Ink.soft)
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .padding(18)
    .card()
  }
}

/// Le chevron d'une ligne qui s'ouvre : vers la suite de la ligne, puis vers le bas.
struct Caret: View {
  @Environment(\.layoutDirection) private var direction
  var isOpen: Bool
  var body: some View {
    let back = direction == .rightToLeft
    Image(systemName: back ? "chevron.left" : "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(.tertiary)
      .rotationEffect(.degrees(isOpen ? (back ? -90 : 90) : 0)).latin()
  }
}

extension View {
  /// Du code, un chemin, un terminal, une somme de lignes : de gauche à droite dans toutes les langues.
  func latin() -> some View { environment(\.layoutDirection, .leftToRight) }

  /// Un texte que l'app n'a pas écrit garde le sens de sa langue, et s'aligne comme elle.
  func reading(_ text: String, fills: Bool = true) -> some View { modifier(Reading(text: text, fills: fills)) }
}

private struct Reading: ViewModifier {
  @Environment(\.layoutDirection) private var direction
  var text: String
  var fills: Bool
  func body(content: Content) -> some View {
    let own: LayoutDirection = text.readsRightToLeft.map { $0 ? .rightToLeft : .leftToRight } ?? direction
    content.frame(maxWidth: fills && own != direction ? .infinity : nil, alignment: .leading).environment(\.layoutDirection, own)
  }
}

/// « +12 −3 », lisible sans les couleurs.
struct Lines: View {
  var added: Int
  var removed: Int
  var body: some View {
    HStack(spacing: 6) {
      if added > 0 { Text("+\(added)").foregroundStyle(Ink.ok) }
      if removed > 0 { Text("−\(removed)").foregroundStyle(Ink.danger) }
    }
    .font(.caption.weight(.semibold)).monospacedDigit().latin()
    .accessibilityElement(children: .ignore)
    .accessibilityLabel(Format.joined([Format.plural(added, "ligne ajoutée", "lignes ajoutées"), Format.plural(removed, "ligne retirée", "lignes retirées")]))
  }
}

struct DiffView: View {
  var patch: String
  /// Un aperçu : quelques lignes, coupées à droite. Il ne défile pas, pour laisser passer le geste de la carte.
  var limit: Int?
  @State private var room: CGFloat = 0
  @State private var shown = 200

  var body: some View {
    let all = DiffLine.parse(patch).filter { $0.kind != .hunk || limit == nil }
    let lines = Array(all.prefix(limit ?? shown))
    Group {
      if limit != nil {
        let margin = lines.filter { !$0.text.isEmpty }.map { $0.text.prefix { $0 == " " }.count }.min() ?? 0
        VStack(alignment: .leading, spacing: 0) { ForEach(lines) { row($0, String($0.text.dropFirst(margin))) } }.accessibilityElement(children: .combine)
      } else {
        // Toutes les lignes à la largeur de la plus longue : les fonds se rejoignent.
        let width = max(room, Self.width(lines))
        ScrollView(.horizontal, showsIndicators: false) {
          LazyVStack(alignment: .leading, spacing: 0) { ForEach(lines) { row($0, $0.text) } }.frame(width: width)
        }
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { room = $0 }
      }
    }
    .latin()
    .padding(.vertical, 6)
    .background(Ink.sunken, in: .rect(cornerRadius: 14))
    .clipShape(.rect(cornerRadius: 14))
    if all.count > lines.count {
      let rest = Format.plural(all.count - lines.count, "autre ligne", "autres lignes")
      if limit != nil { Text(tr("Et \(rest)")).font(.caption).foregroundStyle(Ink.soft) } else {
        Button(tr("Afficher la suite, \(rest)")) { shown += 400 }.font(.caption.weight(.medium))
      }
    }
  }

  private func row(_ line: DiffLine, _ text: String) -> some View {
    HStack(spacing: 8) {
      Text((line.kind == .removed ? line.old : line.new).map(String.init) ?? "").foregroundStyle(Ink.soft).lineLimit(1).frame(minWidth: 24, alignment: .trailing)
      Text(mark(line.kind)).foregroundStyle(tint(line.kind))
      Text(line.kind == .hunk ? "…" : text.isEmpty ? " " : text).lineLimit(1).foregroundStyle(line.kind == .hunk ? .secondary : .primary)
    }
    .font(.caption.monospaced())
    .padding(.horizontal, 8).padding(.vertical, 1.5)
    .frame(maxWidth: .infinity, alignment: .leading)
    .background(line.kind == .added ? Ink.added : line.kind == .removed ? Ink.removed : .clear)
    .accessibilityElement(children: .ignore)
    .accessibilityLabel("\(line.kind == .added ? tr("Ajouté") : line.kind == .removed ? tr("Retiré") : "") \(line.text)")
  }

  /// Chasse fixe : la plus longue ligne donne la largeur. Les idéogrammes et les emoji en prennent deux.
  private static func width(_ lines: [DiffLine]) -> CGFloat {
    let font = UIFont.monospacedSystemFont(ofSize: UIFont.preferredFont(forTextStyle: .caption1).pointSize, weight: .regular)
    let cell = ("0" as NSString).size(withAttributes: [.font: font]).width
    let longest = lines.map { $0.text.unicodeScalars.reduce(0) { $0 + ($1.value > 0x1100 ? 2 : $1 == "\t" ? 4 : 1) } }.max() ?? 0
    return CGFloat(longest + 6) * cell + 40
  }

  private func mark(_ kind: DiffLine.Kind) -> String { kind == .added ? "+" : kind == .removed ? "−" : " " }
  private func tint(_ kind: DiffLine.Kind) -> Color { kind == .added ? Ink.ok : kind == .removed ? Ink.danger : Ink.soft }
}

/// Un fichier modifié, son diff sous le doigt.
struct FileChangeRow: View {
  var file: FileChange
  @State private var isOpen = false

  var body: some View {
    VStack(alignment: .leading, spacing: 8) {
      Button { withAnimation(.snappy) { isOpen.toggle() } } label: {
        HStack(spacing: 8) {
          VStack(alignment: .leading, spacing: 1) {
            Text(Format.name(of: file.path)).font(.subheadline.weight(.medium)).lineLimit(1)
            // À la racine du projet, le chemin n'est que le nom.
            if file.path.contains("/") { Text(file.path).font(.caption).foregroundStyle(Ink.soft).lineLimit(1).truncationMode(.head) }
          }
          Spacer(minLength: 8)
          Lines(added: file.added, removed: file.removed)
          Caret(isOpen: isOpen)
        }
        .contentShape(.rect)
      }
      .buttonStyle(.plain)
      if isOpen {
        if file.patch.isEmpty { Text(tr("Pas d’aperçu : le fichier est binaire, vide, renommé ou trop gros.")).font(.caption).foregroundStyle(Ink.soft) } else { DiffView(patch: file.patch) }
        if file.truncated { Text(tr("La suite se lit sur le serveur.")).font(.caption).foregroundStyle(Ink.soft) }
      }
    }
  }
}

/// Un niveau qui baisse à mesure que le compte s'use.
struct Level: View {
  var window: Quota.Window

  private var tint: Color { window.rest < 10 ? Ink.danger : window.rest < 25 ? Ink.warn : Ink.water }

  var body: some View {
    VStack(alignment: .leading, spacing: 5) {
      HStack(alignment: .firstTextBaseline) {
        Text(window.name).font(.subheadline)
        Spacer()
        Text(tr("reste \(Format.percent(window.rest))")).font(.subheadline.weight(.semibold)).monospacedDigit().contentTransition(.numericText())
      }
      GeometryReader { box in
        Capsule().fill(Ink.sunken).overlay(alignment: .leading) { Capsule().fill(tint.gradient).frame(width: max(8, box.size.width * window.rest / 100)) }
      }
      .frame(height: 10)
      Text(window.resetsAtMs.map { tr("Se renouvelle \(Format.when(ms: $0))") } ?? tr("Vient de se renouveler")).font(.caption).foregroundStyle(Ink.soft)
    }
    .accessibilityElement(children: .combine)
  }
}

struct CopyButton: View {
  var text: String
  var label = tr("Copier")
  @State private var copied = false

  var body: some View {
    Button {
      UIPasteboard.general.string = text
      Haptics.tick()
      copied = true
    } label: { Image(systemName: copied ? "checkmark" : "doc.on.doc").contentTransition(.symbolEffect(.replace)) }
      .accessibilityLabel(copied ? tr("Copié") : label)
      .task(id: copied) {
        guard copied else { return }
        try? await Task.sleep(for: .seconds(1.4))
        copied = false
      }
  }
}
