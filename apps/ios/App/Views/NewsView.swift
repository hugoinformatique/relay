import RelayKit
import SwiftUI

/// Les nouveautés à annoncer après une mise à jour, une seule fois.
@Observable final class News {
  private static let key = "newsSeen"
  private static let all = Bundle.main.url(forResource: "notes", withExtension: "json").flatMap { try? Data(contentsOf: $0) }.map(ReleaseNotes.list) ?? []

  static var history: [ReleaseNotes] { ReleaseNotes.history(current: UpdateWatch.installed, in: all) }

  /// La plus récente d'abord. Vide : rien à annoncer.
  private(set) var due: [ReleaseNotes] = []
  private var isDecided = false

  /// Au premier écran seulement : ensuite, relier un premier serveur ferait passer une installation neuve
  /// pour une mise à jour.
  func decide(configured: Bool) {
    guard !isDecided else { return }
    isDecided = true
    due = ReleaseNotes.unseen(current: UpdateWatch.installed, seen: UserDefaults.standard.string(forKey: Self.key), configured: configured, in: Self.all)
    if due.isEmpty { seen() }
  }

  func seen() { UserDefaults.standard.set(UpdateWatch.installed, forKey: Self.key) }

  func close() { due = [] }
}

/// La feuille d'après mise à jour. Une fenêtre déjà ouverte, ou le verrou, passent d'abord.
struct NewsSheet: ViewModifier {
  @Environment(AppModel.self) private var model

  private var isFree: Bool { model.sheet == nil && !model.isLocked && model.store != nil }

  func body(content: Content) -> some View {
    content
      .task { model.news.decide(configured: model.store != nil) }
      .sheet(isPresented: Binding { !model.news.due.isEmpty && isFree } set: { if !$0, isFree { model.news.close() } }) {
        NewsView(releases: model.news.due)
          .safeAreaInset(edge: .bottom) {
            Button { model.news.close() } label: { Text("Continuer").fontWeight(.semibold).frame(maxWidth: .infinity) }
              .prominent()
              .controlSize(.large)
              .padding(.horizontal, 24)
              .padding(.vertical, 10)
              // Sans fond, le texte se lit à travers le bouton.
              .background(Ink.page)
          }
          .onAppear { model.news.seen() }
          .tint(Ink.accent)
      }
  }
}

/// La première version en entier, les autres repliées.
struct NewsView: View {
  var releases: [ReleaseNotes]

  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 24) {
        Text("Quoi de neuf")
          .font(.largeTitle.bold())
          .accessibilityAddTraits(.isHeader)
        if let latest = releases.first { Release(release: latest) }
        ForEach(releases.dropFirst(), id: \.version) { release in
          DisclosureGroup("Version \(release.version)") { Release(release: release).padding(.top, 12) }
            .font(.headline)
        }
      }
      .frame(maxWidth: .infinity, alignment: .leading)
      .padding(.horizontal, 24)
      .padding(.vertical, 32)
    }
    .background(Ink.page)
  }

  private struct Release: View {
    var release: ReleaseNotes

    var body: some View {
      VStack(alignment: .leading, spacing: 24) {
        Text(release.title).font(.title3).foregroundStyle(Ink.soft)
        ForEach(ReleaseNotes.Item.Kind.allCases, id: \.self) { kind in
          let items = release.items.filter { $0.kind == kind }
          if !items.isEmpty {
            VStack(alignment: .leading, spacing: kind == .new ? 20 : 12) {
              if let heading = Self.heading(kind) { Text(heading).font(.title3.bold()).accessibilityAddTraits(.isHeader) }
              ForEach(items, id: \.title) { item in
                VStack(alignment: .leading, spacing: 3) {
                  Text(item.title).font(kind == .new ? .headline : .subheadline.weight(.semibold))
                  Text(item.body).font(kind == .new ? .body : .subheadline).foregroundStyle(Ink.soft)
                }
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityElement(children: .combine)
              }
            }
          }
        }
      }
      .font(.body)
    }

    private static func heading(_ kind: ReleaseNotes.Item.Kind) -> String? {
      switch kind {
      case .new: nil
      case .better: "Amélioré"
      case .fixed: "Corrigé"
      case .security: "Sécurité"
      }
    }
  }
}
