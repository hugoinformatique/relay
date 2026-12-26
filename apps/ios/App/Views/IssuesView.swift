import RelayKit
import SwiftUI

/// Ce qui attend d'être fait, ce qui vous est confié d'abord. La section vit dans la liste des relectures.
struct IssueSections: View {
  @Environment(ServerStore.self) private var store

  var body: some View {
    Loaded(value: store.issues, failure: store.failures[.issues], retry: { await store.read(.issues) }) { issues in
      let groups = TicketGroups(issues)
      switch issues.access {
      case .toolMissing: Quiet(title: "L’outil de GitHub manque sur le serveur", message: "Installez-le depuis l’app Mac, dans Pull requests.").bare()
      case .signedOut: Quiet(title: "GitHub n’est pas connecté", message: "Connectez le compte du serveur depuis l’app Mac, dans Pull requests.").bare()
      case .noRepository: Quiet(title: "Aucun projet n’est relié à GitHub", message: "Les tickets apparaissent ici pour les projets dont le dépôt distant est sur github.com.").bare()
      default: if groups.isEmpty { Quiet(title: "Aucun ticket ouvert", message: "Un ticket décrit un problème ou une demande. Vous pouvez le confier à un agent.").bare() }
      }
      section("Confiés à vous", groups.mine)
      section(groups.mine.isEmpty ? nil : "Les autres", groups.others)
      let missing = notes(issues)
      if !missing.isEmpty { Text(missing).font(.footnote).foregroundStyle(Ink.soft).bare() }
    }
  }

  private func notes(_ issues: Issues) -> String {
    var lines = issues.repositories.filter { ($0.open ?? 0) > $0.issues.count }
      .map { "\($0.name) a \($0.open ?? 0) tickets ouverts. Relay montre les \($0.issues.count) derniers modifiés." }
    let hidden = issues.repositories.filter { !$0.readable }.map(\.name)
    if !hidden.isEmpty { lines.append("GitHub ne montre pas les tickets de \(Format.list(hidden)). Ils sont fermés sur ce dépôt, ou ce compte n’y a pas accès.") }
    return lines.joined(separator: "\n")
  }

  @ViewBuilder private func section(_ title: String?, _ tickets: [FoundTicket]) -> some View {
    if !tickets.isEmpty {
      Section {
        ForEach(tickets) { found in NavigationLink(value: Route.issue(project: found.project, number: found.ticket.number)) { row(found) }.rowCard() }
      } header: { if let title { SectionTitle(title, count: tickets.count) } }
    }
  }

  private func row(_ found: FoundTicket) -> some View {
    let ticket = found.ticket
    return VStack(alignment: .leading, spacing: 4) {
      Text(ticket.title).font(.body.weight(.semibold)).lineLimit(3)
      Text("#\(ticket.number) par \(ticket.author ?? "un compte supprimé")\(ticket.updatedAtMs.map { ", \(Format.ago(ms: $0))" } ?? ""), \(Format.name(of: found.repository))").font(.subheadline).foregroundStyle(Ink.soft)
      // Une session terminée ne s'occupe plus de rien, même si la liste date d'avant.
      if ticket.sessionId.flatMap(store.session) != nil { Text("Une session s’en occupe").font(.subheadline).foregroundStyle(Ink.soft) }
      else if let pull = ticket.pulls.first { Text("Pull request #\(pull) ouverte").font(.subheadline).foregroundStyle(Ink.soft) }
    }
    .padding(.vertical, 3)
    .accessibilityElement(children: .combine)
  }
}

/// Un ticket : ce qu'il demande, ce qui s'en dit, et à qui le confier.
struct IssueView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @Environment(\.openURL) private var openURL
  var project: String
  var number: Int
  @State private var issue: IssueDetail?
  @State private var failure: Failure?
  @State private var isGiving = false

  var body: some View {
    List {
      Loaded(value: issue, failure: failure, retry: read) { issue in
        Section {
          VStack(alignment: .leading, spacing: 6) {
            Text(issue.title).font(.title2.weight(.bold)).fixedSize(horizontal: false, vertical: true)
            Text("Écrit par \(issue.author ?? "un compte supprimé")").font(.subheadline)
            Group {
              Text("Ticket #\(issue.number) de \(store.projects?.first { $0.id == project }?.name ?? issue.repository)\(issue.createdAtMs.map { ", ouvert \(Format.when(ms: $0))" } ?? "")")
              if !issue.labels.isEmpty { Text("Libellés : \(Format.list(issue.labels.map(\.name)))") }
              if !issue.assignees.isEmpty { Text("Confié à \(Format.list(issue.assignees))") }
              if !issue.open { Text("Ce ticket est fermé.") }
            }
            .font(.subheadline).foregroundStyle(Ink.soft)
          }
          .bare(EdgeInsets(top: 4, leading: 16, bottom: 4, trailing: 16))
          if let session = issue.sessionId.flatMap(store.session) {
            Button { model.paths[model.tab, default: []].append(.session(session.id)) } label: { Text("Ouvrir la session").fontWeight(.semibold).frame(maxWidth: .infinity) }
              .listButton().bare()
          } else if issue.open {
            Button { isGiving = true } label: { Text("Confier à un agent").fontWeight(.semibold).frame(maxWidth: .infinity) }
              .listButton().disabled(store.link != .online).bare()
          }
          ForEach(issue.pulls, id: \.self) { pull in NavigationLink("Voir la pull request #\(pull)", value: Route.pull(project: project, number: pull)).rowCard() }
        }
        let words = readable(issue.body)
        Section {
          if words.isEmpty { Text("Aucune description").foregroundStyle(Ink.soft).rowCard() } else { MarkdownView(text: words).padding(.vertical, 4).rowCard() }
        } header: { SectionTitle("Description") }
        if !issue.commentsList.isEmpty {
          Section {
            ForEach(Array(issue.commentsList.enumerated()), id: \.offset) { _, comment in
              VStack(alignment: .leading, spacing: 6) {
                HStack {
                  Text(comment.author ?? "un compte supprimé").font(.subheadline.weight(.semibold))
                  Spacer(minLength: 8)
                  if let at = comment.atMs { Text(Format.ago(ms: at)).font(.subheadline).foregroundStyle(Ink.soft) }
                }
                MarkdownView(text: readable(comment.body), size: .small)
              }
              .padding(.vertical, 3).rowCard()
            }
          } header: { SectionTitle("Discussion") } footer: { if issue.discussionTruncated { Note("Les commentaires les plus anciens manquent. Ils se lisent sur GitHub.") } }
        }
      }
    }
    .listStyle(.insetGrouped).page()
    .navigationTitle("#\(number)").toolbarTitleDisplayMode(.inline)
    .toolbarVisibility(.hidden, for: .tabBar)
    .toolbar {
      if let issue, let url = URL(string: issue.url), url.host() == "github.com" {
        ToolbarItem(placement: .topBarTrailing) { Button("Voir sur GitHub", systemImage: "safari") { openURL(url) } }
      }
    }
    .refreshable { await read() }
    // Une session a pu le prendre depuis la dernière visite, d'ici ou d'un autre appareil.
    .task {
      if store.projects == nil { await store.read(.projects) }
      await read()
    }
    .sheet(isPresented: $isGiving) { StartIssueSheet(project: project, number: number, session: issue?.sessionId.flatMap(store.session)) { await read() }.environment(store).environment(model).tint(Ink.accent) }
  }

  private func read() async {
    do { (issue, failure) = (try await store.api.issue(project, number), nil) }
    catch is CancellationError {} catch { failure = error as? Failure ?? .offline }
  }
}

private struct StartIssueSheet: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @Environment(\.dismiss) private var dismiss
  var project: String
  var number: Int
  /// Celle qui s'en est chargée entre-temps.
  var session: Session?
  var changed: () async -> Void
  @State private var tool: ToolId = .claude
  @State private var account: String?
  @State private var note = ""
  @State private var isSending = false
  @State private var failure: Failure?

  private var tools: [ToolId] {
    let installed = (store.tools ?? []).filter(\.installed).map(\.id)
    return store.tools == nil ? [.claude, .codex] : installed
  }
  private var accounts: [Account] { (store.accounts?.accounts ?? []).filter { $0.tool == tool && $0.login != .loggedOut } }
  private var advised: String? { store.advice(for: tool)?.accountId }

  var body: some View {
    NavigationStack {
      Form {
        Section {
          Text("Relay ouvre une session dans une copie du projet, sur sa propre branche. L’agent corrige, vérifie, puis ouvre une pull request, avec la consigne de ne pas la fusionner.")
          Text("N’importe qui peut écrire un ticket. Relisez-le avant de le confier.").foregroundStyle(Ink.soft)
        }
        .font(.subheadline).listRowBackground(Ink.card)
        Section {
          if tools.isEmpty { Text("Installez et connectez Claude Code ou Codex pour confier un ticket.").foregroundStyle(Ink.warn) }
          else { Picker("Outil", selection: $tool) { ForEach(tools, id: \.self) { Text($0.name).tag($0) } } }
          if accounts.count > 1 {
            Picker("Compte", selection: $account) {
              ForEach(accounts) { one in
                let name = one.default ? "Principal" : one.label
                Text(one.id == advised ? "\(name), conseillé" : name).tag(String?.some(one.id))
              }
            }
          }
        }
        .listRowBackground(Ink.card)
        Section {
          TextField("Vos consignes", text: $note, prompt: .hint("Par exemple : commence par écrire un test qui montre le problème"), axis: .vertical).lineLimit(3...8)
            .accessibilityLabel("Vos consignes, facultatives")
        } header: { Note("Vos consignes, facultatives").textCase(nil) }
          .listRowBackground(Ink.card)
        if let failure { Section { FailureView(failure: failure) }.listRowInsets(EdgeInsets()).listRowBackground(Color.clear) }
      }
      .page()
      .navigationTitle("Confier ce ticket").toolbarTitleDisplayMode(.inline)
      .toolbar {
        ToolbarItem(placement: .cancellationAction) { Button("Fermer", systemImage: "xmark") { dismiss() } }
        ToolbarItem(placement: .confirmationAction) {
          if let session, !isSending {
            Button { dismiss(); model.show(session: session.id) } label: { Text("Ouvrir la session").foregroundStyle(.white) }.prominent()
          } else {
            Button { give() } label: { if isSending { ProgressView() } else { Text("Confier").foregroundStyle(.white) } }
              .prominent().disabled(isSending || tools.isEmpty)
          }
        }
      }
    }
    .presentationDetents([.large])
    .task {
      async let tools: Void = store.read(.tools)
      async let accounts: Void = store.read(.accounts)
      async let usage: Void = store.read(.usage)
      _ = await (tools, accounts, usage)
      if !self.tools.contains(tool), let first = self.tools.first { tool = first }
      propose()
    }
    .onChange(of: tool) { propose() }
  }

  /// Le compte conseillé est proposé, l'utilisateur décide.
  private func propose() { account = advised ?? accounts.first { $0.default }?.id }

  private func give() {
    Task {
      (isSending, failure) = (true, nil)
      defer { isSending = false }
      do {
        let written = note.trimmingCharacters(in: .whitespacesAndNewlines)
        let session = try await store.api.start(issue: number, in: project, StartIssue(accountId: account, kind: tool == .codex ? .codex : .claude, note: written.isEmpty ? nil : written))
        await store.read(.sessions)
        Haptics.drop()
        dismiss()
        model.show(session: session.id)
      } catch {
        Haptics.failure()
        failure = error as? Failure ?? .offline
      }
      // Refusé ou non, le ticket a pu changer de mains : on le relit.
      await changed()
      await store.read(.issues)
    }
  }
}
