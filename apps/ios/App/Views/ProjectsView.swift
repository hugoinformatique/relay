import RelayKit
import SwiftUI

struct ProjectsView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @State private var search = ""

  var body: some View {
    NavigationStack(path: Binding { model.paths[.projects] ?? [] } set: { model.paths[.projects] = $0 }) {
      List {
        Loaded(value: store.projects, failure: store.failures[.projects], retry: { await store.read(.projects) }) { projects in
          let found = sorted(projects)
          if projects.isEmpty { Quiet(title: "Aucun projet", message: "Relay montre les dépôts Git de votre dossier personnel sur le serveur.").bare() } else if found.isEmpty { ContentUnavailableView.search(text: search).bare() }
          Section { ForEach(found) { project in NavigationLink(value: Route.project(project.id)) { ProjectRow(project: project, working: working(in: project)) }.rowCard() } }
        }
      }
      .listStyle(.insetGrouped).page()
      .searchable(text: $search, prompt: "Chercher un projet")
      .refreshable { await store.read(.projects) }
      .navigationTitle("Projets")
      .navigationDestination(for: Route.self) { Destination(route: $0) }
    }
    .task { await store.read(.projects) }
  }

  private func working(in project: Project) -> Int { (store.sessions ?? []).count { $0.mood == .working && $0.belongs(to: project.path) } }

  /// Le travail le plus récent d'abord.
  private func sorted(_ projects: [Project]) -> [Project] {
    projects.filter { search.isEmpty || $0.name.localizedStandardContains(search) }
      .sorted { ($0.git?.lastCommit?.committedAtMs ?? 0) > ($1.git?.lastCommit?.committedAtMs ?? 0) }
  }
}

private struct ProjectRow: View {
  var project: Project
  var working: Int

  var body: some View {
    HStack(alignment: .top, spacing: 12) {
      VStack(alignment: .leading, spacing: 3) {
        HStack(spacing: 6) {
          Text(project.name).font(.body.weight(.semibold)).lineLimit(1)
          if working > 0 { LivingDrop(size: 18) }
        }
        if let git = project.git {
          Label(git.branch ?? "Détaché", systemImage: "arrow.triangle.branch").font(.subheadline).foregroundStyle(Ink.soft).lineLimit(1).labelIconToTitleSpacing(4)
          if let commit = git.lastCommit { Text(commit.subject).font(.subheadline).foregroundStyle(Ink.soft).lineLimit(1) }
        } else { Text("Sans historique Git").font(.subheadline).foregroundStyle(Ink.soft) }
      }
      Spacer(minLength: 8)
      VStack(alignment: .trailing, spacing: 3) {
        if let commit = project.git?.lastCommit { Text(Format.ago(ms: commit.committedAtMs)).font(.subheadline).foregroundStyle(Ink.soft) }
        if let changes = project.git?.changes, changes > 0 { Text(Format.plural(changes, "modifié", "modifiés")).font(.caption.weight(.medium)).foregroundStyle(Ink.accent) }
      }
    }
    .padding(.vertical, 3)
    .accessibilityElement(children: .combine)
  }
}

extension GitSummary {
  var changes: Int { conflicted + modified + staged + untracked }
}

struct ProjectView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  var id: String
  @State private var detail: ProjectDetail?
  @State private var failure: Failure?
  @State private var graph: Graph?
  @State private var branches: [Branch]?
  @State private var visit: SiteVisit?
  @State private var removing: Worktree?

  var body: some View {
    List {
      Loaded(value: detail, failure: failure, retry: read) { project in
        if let git = project.git { Section { GitState(git: git).rowCard() } }
        let sites = store.sites.filter { $0.projectId == project.id }
        if !sites.isEmpty {
          Section {
            ForEach(sites, id: \.port) { site in Button { visit = SiteVisit(site, store: store) } label: { SiteRow(site: site) }.buttonStyle(.plain).rowCard() }
          } header: { SectionTitle("Apps en développement") }
        }
        let sessions = (store.sessions ?? []).filter { $0.belongs(to: project.path) }.byTeam
        if !sessions.isEmpty {
          Section {
            ForEach(sessions) { session in
              NavigationLink(value: Route.session(session.id)) { SessionRow(session: session, line: store.line(session.id)) }
                .padding(.leading, sessions.contains { $0.id == session.lead } ? 22 : 0).rowCard()
            }
          } header: { SectionTitle("Sessions ici") }
        }
        if !project.files.isEmpty {
          Section {
            if store.can("projects.commit") {
              NavigationLink(value: Route.review(project: id, folder: nil, session: nil)) { Label("Relire et enregistrer", systemImage: "checklist").foregroundStyle(Ink.accent) }.rowCard()
            }
            ForEach(project.files, id: \.path) { ChangedRow(file: $0).rowCard() }
            if project.filesTruncated { Text("La suite se lit sur le serveur.").font(.footnote).foregroundStyle(Ink.soft).rowCard() }
          } header: { SectionTitle("Pas encore enregistré", count: project.files.count) }
        }
        if let commits = graph?.commits, !commits.isEmpty {
          Section { ForEach(commits.prefix(25), id: \.commit.hash) { CommitRow(entry: $0).rowCard() } } header: { SectionTitle("Derniers commits") }
        }
        if let local = branches?.filter({ !$0.remote }), local.count > 1 {
          Section { ForEach(local, id: \.name) { BranchRow(branch: $0).rowCard() } } header: { SectionTitle("Branches", count: local.count) }
        }
        if project.worktrees.count > 1 {
          Section {
            ForEach(project.worktrees, id: \.path) { copy in
              VStack(alignment: .leading, spacing: 1) {
                Text(copy.branch ?? "Détaché").font(.body)
                Text(copy.path).font(.caption).foregroundStyle(Ink.soft).lineLimit(1).truncationMode(.head)
              }
              .rowCard()
              .swipeActions { actions(copy, tint: true) }
              .contextMenu { actions(copy, tint: false) }
            }
          } header: { SectionTitle("Copies de travail") }
        }
      }
    }
    .listStyle(.insetGrouped).page()
    .navigationTitle(detail?.name ?? id).toolbarTitleDisplayMode(.inline)
    .toolbar {
      ToolbarItem(placement: .topBarTrailing) {
        Button("Nouvelle session ici", systemImage: "plus") { model.sheet = .newSession(folder: detail?.path, draft: "") }.prominent().disabled(detail == nil)
      }
    }
    .refreshable { await read() }
    .task { await read() }
    .task { await store.followSites() }
    .fullScreenCover(item: $visit) { SiteView(visit: $0) }
    .onChange(of: store.projects) { Task { await read() } }
    .confirmationDialog("Retirer la copie « \(removing.map(name) ?? "") » ?", isPresented: Binding { removing != nil } set: { if !$0 { removing = nil } }, titleVisibility: .visible, presenting: removing) { copy in
      Button("Retirer la copie", role: .destructive) { remove(copy) }
    } message: { _ in Text("Son dossier est effacé du serveur, avec les fichiers que Git ignore. Rien n’est retiré si elle contient du travail non enregistré, et sa branche reste si elle n’est pas fusionnée.") }
  }

  private func name(_ copy: Worktree) -> String { copy.branch ?? Format.name(of: copy.path) }

  @ViewBuilder private func actions(_ copy: Worktree, tint: Bool) -> some View {
    Button("Session ici", systemImage: "plus") { model.sheet = .newSession(folder: copy.path, draft: "") }.tint(tint ? Ink.accent : nil)
    if !copy.main, store.can("projects.commit") {
      Button("Relire et enregistrer", systemImage: "checklist") { model.paths[model.tab, default: []].append(.review(project: id, folder: copy.path, session: nil)) }.tint(tint ? Ink.water : nil)
    }
    if !copy.main, store.can("projects.copies") {
      Button("Retirer", systemImage: "trash", role: tint ? nil : .destructive) { removing = copy }.tint(tint ? Ink.danger : nil)
    }
  }

  private func remove(_ copy: Worktree) {
    Task {
      await model.attempt { _ = try await store.api.removeCopy(id, copy.path) }
      await read()
    }
  }

  private func read() async {
    async let graph = try? store.api.graph(id)
    async let branches = try? store.api.branches(id)
    do { (detail, failure) = (try await store.api.project(id), nil) } catch is CancellationError { return } catch { failure = error as? Failure ?? .offline }
    if let next = await graph { self.graph = next }
    if let next = await branches { self.branches = next }
  }

  private struct GitState: View {
    var git: GitSummary

    var body: some View {
      VStack(alignment: .leading, spacing: 6) {
        Label(git.branch ?? "Détaché", systemImage: "arrow.triangle.branch").font(.headline).labelIconToTitleSpacing(6)
        Text(sentence).font(.subheadline).foregroundStyle(git.conflicted > 0 ? Ink.danger : Ink.soft)
      }
      .padding(.vertical, 2)
    }

    private var sentence: String {
      if git.conflicted > 0 { return "\(Format.plural(git.conflicted, "fichier en conflit", "fichiers en conflit")) à régler" }
      var parts: [String] = []
      if git.changes > 0 { parts.append(Format.plural(git.changes, "fichier modifié", "fichiers modifiés")) }
      if let ahead = git.ahead, ahead > 0 { parts.append("\(Format.plural(ahead, "commit", "commits")) à envoyer") }
      if let behind = git.behind, behind > 0 { parts.append("\(Format.plural(behind, "commit", "commits")) à récupérer") }
      if parts.isEmpty { return git.upstream == nil ? "Rien à enregistrer. Branche jamais envoyée." : "À jour avec le dépôt distant" }
      return Format.list(parts)
    }
  }
}

private struct ChangedRow: View {
  var file: ChangedFile

  var body: some View {
    HStack {
      VStack(alignment: .leading, spacing: 1) {
        Text(Format.name(of: file.path)).font(.body).lineLimit(1)
        Text(file.path).font(.caption).foregroundStyle(Ink.soft).lineLimit(1).truncationMode(.head)
      }
      Spacer(minLength: 8)
      Text(word).font(.subheadline).foregroundStyle(file.change == .conflicted ? Ink.danger : Ink.soft)
    }
    .accessibilityElement(children: .combine)
  }

  private var word: String { file.staged ? "\(file.change.word), prêt" : file.change.word }
}

extension ChangeKind {
  var word: String {
    switch self {
    case .added: "ajouté"
    case .modified: "modifié"
    case .deleted: "supprimé"
    case .renamed: "renommé"
    case .untracked: "nouveau"
    case .conflicted: "en conflit"
    case .unknown: "changé"
    }
  }
}

private struct CommitRow: View {
  var entry: GraphCommit

  var body: some View {
    VStack(alignment: .leading, spacing: 2) {
      Text(entry.commit.subject).font(.body).lineLimit(2)
      HStack(spacing: 6) {
        Text("\(entry.commit.author), \(Format.ago(ms: entry.commit.committedAtMs))").lineLimit(1)
        ForEach(entry.refs.filter { !$0.remote }.prefix(2), id: \.name) { Text($0.name).fontWeight(.medium).foregroundStyle(Ink.accent).lineLimit(1) }
      }
      .font(.subheadline).foregroundStyle(Ink.soft)
    }
    .contextMenu { Button("Copier l’identifiant", systemImage: "doc.on.doc") { UIPasteboard.general.string = entry.commit.hash } }
    .accessibilityElement(children: .combine)
  }
}

private struct BranchRow: View {
  var branch: Branch

  var body: some View {
    HStack {
      VStack(alignment: .leading, spacing: 1) {
        Text(branch.name).font(.body.weight(branch.current ? .semibold : .regular)).lineLimit(1).truncationMode(.middle)
        if let commit = branch.lastCommit { Text(commit.subject).font(.caption).foregroundStyle(Ink.soft).lineLimit(1) }
      }
      Spacer(minLength: 8)
      if branch.current { Text("active").font(.subheadline).foregroundStyle(Ink.soft) } else if let commit = branch.lastCommit { Text(Format.ago(ms: commit.committedAtMs)).font(.subheadline).foregroundStyle(Ink.soft) }
    }
    .accessibilityElement(children: .combine)
  }
}
