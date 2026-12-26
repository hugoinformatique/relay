import RelayKit
import SwiftUI
import UserNotifications
import WidgetKit

struct SettingsView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store: ServerStore?
  @Environment(\.dismiss) private var dismiss
  @Environment(\.openURL) private var openURL
  @AppStorage(Choice.island, store: Vault.shared) private var island = true
  @AppStorage(Choice.asks, store: Vault.shared) private var asks = true
  @AppStorage(Choice.done, store: Vault.shared) private var done = true
  @AppStorage(Choice.limits, store: Vault.shared) private var limits = true
  @AppStorage(Choice.faceForApproval, store: Vault.shared) private var face = false
  @AppStorage(LockChoice.key, store: Vault.shared) private var lock = false
  @State private var permission: UNAuthorizationStatus?
  @State private var removing: Server?
  @AppStorage(DailyReminder.key, store: Vault.shared) private var reminder = false
  @AppStorage(DailyReminder.timeKey, store: Vault.shared) private var reminderMinutes = DailyReminder.evening

  private var reminderTime: Binding<Date> {
    Binding { Calendar.current.date(bySettingHour: reminderMinutes / 60, minute: reminderMinutes % 60, second: 0, of: .now) ?? .now }
    set: { date in
      let parts = Calendar.current.dateComponents([.hour, .minute], from: date)
      reminderMinutes = (parts.hour ?? 0) * 60 + (parts.minute ?? 0)
    }
  }

  var body: some View {
    NavigationStack {
      List {
        Section {
          ForEach(model.servers) { server in
            Button { model.open(server) } label: {
              HStack {
                VStack(alignment: .leading, spacing: 1) {
                  Text(server.name).foregroundStyle(.primary)
                  Text(server.host).font(.caption).foregroundStyle(Ink.soft)
                }
                Spacer()
                if server == store?.server { Image(systemName: "checkmark").fontWeight(.semibold).foregroundStyle(Ink.accent) }
              }
              .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .swipeActions { Button("Retirer", systemImage: "trash") { removing = server }.tint(Ink.danger) }
          }
          Button("Relier un serveur", systemImage: "qrcode.viewfinder") { model.sheet = .scanner }
          if store?.server.isDemo == true { Button("Quitter la démonstration", systemImage: "arrow.uturn.backward") { Task { await model.remove(.demo) }; dismiss() } } else { Button("Ouvrir la démonstration", systemImage: "play.circle") { model.open(.demo); dismiss() } }
        } header: { SectionTitle("Serveurs") }.listRowBackground(Ink.card)

        if let store {
          Section {
            NavigationLink("État du serveur") { ServerView() }
            NavigationLink("Outils IA") { ToolsView() }
            NavigationLink("Dictée") { VoiceView() }
            if store.can("prompts") { NavigationLink("Demandes enregistrées") { PromptSettingsView() } }
            NavigationLink("Appareils autorisés") { DevicesView() }
          } header: { SectionTitle(store.server.name) }.listRowBackground(Ink.card)
        }

        Section {
          if permission == .denied {
            Button("Autoriser dans les réglages d’iOS") { if let url = URL(string: UIApplication.openNotificationSettingsURLString) { openURL(url) } }
          } else if permission == .notDetermined { Button("Autoriser les notifications") { Task { _ = await AppDelegate.askPermission(); await look() } } }
          Toggle("Île et écran verrouillé", isOn: $island).tint(Ink.action)
          Toggle("Un agent vous attend", isOn: $asks).tint(Ink.action)
          Toggle("Un agent a terminé", isOn: $done).tint(Ink.action)
          Toggle("Un compte atteint sa limite", isOn: $limits).tint(Ink.action)
          if let store, !store.server.isDemo { NavigationLink { PushView() } label: { LabeledContent("Envois du serveur", value: Phone.pushEnvironment == nil ? "Indisponibles" : store.push.map { $0.key == nil ? "À configurer" : $0.registered ? "Prêts" : "En attente" } ?? "") } }
        } header: { SectionTitle("Être prévenu") } footer: { Note("Tant que l’app est ouverte, l’île suit vos agents. App fermée, c’est votre serveur qui la met à jour, avec un contenu qu’Apple ne peut pas lire.") }
          .listRowBackground(Ink.card)

        if store?.can("digest") == true || reminder {
          Section {
            Toggle("Rappel quotidien", isOn: $reminder).tint(Ink.action)
            if reminder { DatePicker("Heure", selection: reminderTime, displayedComponents: .hourAndMinute) }
          } footer: { Note(permission == .denied ? "Autorisez les notifications dans les réglages d’iOS pour recevoir ce rappel." : "Une notification à l’heure choisie, pour relire la journée.") }
            .listRowBackground(Ink.card)
        }

        Section {
          Toggle("Face ID avant d’autoriser", isOn: $face).tint(Ink.action)
          Toggle("Verrouiller Relay", isOn: $lock).tint(Ink.action)
        } header: { SectionTitle("Protection") } footer: { Note("Avec Face ID, une autorisation se donne dans l’app seulement, plus depuis l’île, un widget ou une notification. Sur un iPhone verrouillé, iOS demande toujours de déverrouiller avant d’envoyer une réponse.") }
          .listRowBackground(Ink.card)

        Section {
          LabeledContent("Version", value: Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "indisponible")
          if let next = model.update.available { Button("Installer la version \(next.version)", systemImage: "arrow.down.circle") { Task { await model.update.open() } } }
          NavigationLink("Nouveautés") { NewsView(releases: News.history).toolbarTitleDisplayMode(.inline) }
          NavigationLink("Licences") { LicensesView() }
        } header: { SectionTitle("Relay") }.listRowBackground(Ink.card)
      }
      .page()
      .navigationTitle("Réglages").toolbarTitleDisplayMode(.inline)
      .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Fermer", systemImage: "xmark") { dismiss() } } }
    }
    .task {
      await look()
      if let store, !store.server.isDemo { await store.read(.push) }
    }
    // L'autorisation ne se demande qu'au moment d'allumer le rappel.
    .onChange(of: reminder) {
      Task {
        if reminder, await UNUserNotificationCenter.current().notificationSettings().authorizationStatus == .notDetermined { _ = await AppDelegate.askPermission() }
        await look()
        // Refusé, l'interrupteur revient : rien ne doit paraître allumé sans pouvoir sonner.
        if reminder, permission == .denied { reminder = false } else { await DailyReminder.schedule(reminder, minutes: reminderMinutes) }
      }
    }
    .onChange(of: reminderMinutes) { Task { await DailyReminder.schedule(reminder, minutes: reminderMinutes) } }
    .onChange(of: island) {
      Task {
        if island, let store, let live = store.live { await IslandKeeper.shared.show(live, store.server) } else { await IslandKeeper.shared.hideAll() }
        await IslandKeeper.shared.register()
      }
    }
    .onChange(of: face) {
      WidgetCenter.shared.reloadTimelines(ofKind: "agents")
      Task { for server in Vault.servers + [.demo] { await Island.note(nil, server.id) } }
    }
    .onChange(of: [asks, done, limits]) { Task { await IslandKeeper.shared.register() } }
    .confirmationDialog("Retirer « \(removing?.name ?? "") » ?", isPresented: Binding { removing != nil } set: { if !$0 { removing = nil } }, titleVisibility: .visible, presenting: removing) { server in
      Button("Retirer de cet iPhone", role: .destructive) { Task { await model.remove(server); if model.store == nil { dismiss() } } }
    } message: { _ in Text("Les sessions continuent sur le serveur. Pour revenir, il faudra scanner un nouveau code.") }
  }

  private func look() async { permission = await UNUserNotificationCenter.current().notificationSettings().authorizationStatus }
}

private struct ServerView: View {
  @Environment(ServerStore.self) private var store

  var body: some View {
    List {
      Loaded(value: store.health, failure: store.failures[.health], retry: { await store.read(.health) }) { health in
        Section {
          LabeledContent("Machine", value: health.host.hostname)
          LabeledContent("Système", value: health.host.os)
          LabeledContent("Agent Relay", value: health.version)
          LabeledContent("Allumé depuis", value: health.host.uptimeS.map(Self.lasting) ?? "indisponible")
        }.listRowBackground(Ink.card)
        Section {
          Load(name: "Processeur", part: health.cpuPercent.map { $0 / 100 }, words: health.cpuPercent.map(Format.percent) ?? "indisponible")
          Load(name: "Mémoire", capacity: health.memory)
          Load(name: "Disque", capacity: health.disk)
        }.listRowBackground(Ink.card)
      }
    }
    .page().navigationTitle("État du serveur").toolbarTitleDisplayMode(.inline)
    .refreshable { await store.read(.health) }
    .task {
      while !Task.isCancelled {
        await store.read(.health)
        try? await Task.sleep(for: .seconds(5))
      }
    }
  }

  private static func lasting(_ seconds: Int) -> String {
    let days = seconds / 86_400
    return days > 0 ? Format.plural(days, "jour", "jours") : Format.lasting(ms: seconds * 1000)
  }

  private struct Load: View {
    var name: String
    var part: Double?
    var words: String

    init(name: String, part: Double?, words: String) { (self.name, self.part, self.words) = (name, part, words) }
    init(name: String, capacity: Capacity?) {
      self.name = name
      part = capacity.map { 1 - Double($0.availableBytes) / Double(max($0.totalBytes, 1)) }
      words = capacity.map { "\(Format.gigabytes($0.availableBytes)) libres sur \(Format.gigabytes($0.totalBytes))" } ?? "indisponible"
    }

    var body: some View {
      VStack(alignment: .leading, spacing: 6) {
        LabeledContent(name, value: words).monospacedDigit().contentTransition(.numericText())
        if let part {
          GeometryReader { box in
            Capsule().fill(Ink.sunken).overlay(alignment: .leading) { Capsule().fill(part > 0.9 ? Ink.danger : Ink.water).frame(width: max(6, box.size.width * min(1, max(0, part)))) }
          }
          .frame(height: 6)
        }
      }
      .padding(.vertical, 3)
      .animation(.snappy, value: part)
    }
  }
}

private struct ToolsView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store

  var body: some View {
    List {
      Loaded(value: store.tools, failure: store.failures[.tools], retry: { await store.read(.tools) }) { tools in
        Section {
          ForEach(tools) { tool in
            let job = store.jobs.values.filter { $0.subject == tool.id.rawValue }.max { $0.startedAtMs < $1.startedAtMs }
            VStack(alignment: .leading, spacing: 8) {
              HStack {
                VStack(alignment: .leading, spacing: 1) {
                  Text(tool.name).font(.body.weight(.semibold))
                  Text(state(tool)).font(.subheadline).foregroundStyle(Ink.soft)
                }
                Spacer(minLength: 8)
                if job?.state == .running { ProgressView() } else if tool.updateAvailable == true, tool.updateCommand != nil {
                  Button("Mettre à jour") { Task { await model.attempt { _ = try await store.api.update(tool: tool.id); await store.read(.tools) } } }.buttonStyle(.bordered)
                }
              }
              if job?.state == .failed { Text("La mise à jour a échoué. Le détail est dans l’app Mac.").font(.subheadline).foregroundStyle(Ink.danger) }
            }
            .padding(.vertical, 3)
          }
        }.listRowBackground(Ink.card)
        if let others = store.assistants?.filter(\.installed), !others.isEmpty {
          Section { ForEach(others) { LabeledContent($0.name, value: $0.version ?? "installé") } } header: { SectionTitle("Autres assistants") }.listRowBackground(Ink.card)
        }
      }
    }
    .page().navigationTitle("Outils IA").toolbarTitleDisplayMode(.inline)
    .refreshable { await store.read(.tools) }
    .task {
      await store.read(.tools)
      await store.read(.assistants)
    }
  }

  private func state(_ tool: Tool) -> String {
    guard tool.installed else { return "Absent. S’installe depuis l’app Mac." }
    let version = tool.version ?? "version indisponible"
    if tool.updateAvailable == true, let latest = tool.latestVersion { return "\(version), la \(latest) est sortie" }
    return tool.updateAvailable == false ? "\(version), à jour" : version
  }
}

private struct DevicesView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @State private var revoking: RelayKit.Device?

  var body: some View {
    List {
      Loaded(value: store.devices, failure: store.failures[.devices], retry: { await store.read(.devices) }) { devices in
        Section {
          ForEach(devices) { device in
            VStack(alignment: .leading, spacing: 1) {
              Text(device.name)
              Text(device.current ? "Cet iPhone" : device.lastSeenMs.map { "Vu \(Format.when(ms: $0))" } ?? "Jamais utilisé").font(.subheadline).foregroundStyle(Ink.soft)
            }
            .swipeActions { if !device.current { Button("Révoquer", systemImage: "xmark") { revoking = device }.tint(Ink.danger) } }
          }
        } footer: { Note("Un appareil révoqué perd l’accès immédiatement.") }.listRowBackground(Ink.card)
      }
    }
    .page().navigationTitle("Appareils autorisés").toolbarTitleDisplayMode(.inline)
    .task { await store.read(.devices) }
    .confirmationDialog("Révoquer « \(revoking?.name ?? "") » ?", isPresented: Binding { revoking != nil } set: { if !$0 { revoking = nil } }, titleVisibility: .visible, presenting: revoking) { device in
      Button("Révoquer", role: .destructive) { Task { await model.attempt { try await store.api.revoke(device: device.id); await store.read(.devices) } } }
    }
  }
}

/// La clé d'envoi d'Apple, gardée par le serveur : c'est elle qui fait vivre l'île quand l'app est fermée.
private struct PushView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @State private var keyId = ""
  @State private var teamId = ""
  @State private var pem: String?
  @State private var isPicking = false
  @State private var isWorking = false
  @State private var tested: PushOutcome?

  var body: some View {
    List {
      if Phone.pushEnvironment == nil {
        Section { Text("Cette copie de Relay a été signée sans le droit de recevoir des envois d’Apple, comme avec un compte Apple gratuit. L’île et les notifications ne vivent que lorsque l’app est ouverte.") }.listRowBackground(Ink.card)
      } else if let push = store.push {
        if let key = push.key {
          Section {
            LabeledContent("Clé", value: key.keyId)
            LabeledContent("Équipe", value: key.teamId)
            LabeledContent("Cet iPhone", value: push.registered ? "Inscrit" : "Pas encore inscrit")
            if let last = push.last { LabeledContent("Dernier envoi", value: last.accepted ? "Accepté \(Format.when(ms: last.atMs))" : "Refusé \(Format.when(ms: last.atMs))") }
          }.listRowBackground(Ink.card)
          Section {
            Button("Envoyer une notification d’essai") { test() }.disabled(isWorking || !push.registered)
            if let tested, !tested.accepted { Text("Apple a refusé l’envoi : \(tested.reason ?? "raison inconnue").").font(.subheadline).foregroundStyle(Ink.danger) }
            Button("Retirer la clé du serveur", role: .destructive) { change { try await store.api.removePushKey() } }.disabled(isWorking)
          } footer: { if !push.registered { Note("L’inscription se fait seule, dès qu’iOS a donné son jeton à Relay. Vérifiez que les notifications sont autorisées.") } }.listRowBackground(Ink.card)
        } else {
          Section { Text("Votre serveur écrit lui-même à Apple pour tenir l’île à jour. Il lui faut une clé d’envoi, créée une fois dans votre compte développeur : Certificates, Identifiers & Profiles, Keys, Apple Push Notifications service.") }.listRowBackground(Ink.card)
          Section {
            Button(pem == nil ? "Choisir le fichier AuthKey.p8" : "Fichier choisi", systemImage: pem == nil ? "doc.badge.plus" : "checkmark") { isPicking = true }
            TextField("Identifiant de la clé (Key ID)", text: $keyId).textInputAutocapitalization(.characters).autocorrectionDisabled()
            TextField("Identifiant de l’équipe (Team ID)", text: $teamId).textInputAutocapitalization(.characters).autocorrectionDisabled()
          } footer: { Note("La clé part vers votre serveur par la connexion chiffrée et n’est pas gardée sur l’iPhone. Elle donne le droit d’envoyer des notifications à toutes vos apps : gardez-la sur un serveur de confiance.") }.listRowBackground(Ink.card)
          Section {
            Button { save() } label: { if isWorking { ProgressView() } else { Text("Enregistrer la clé") } }
              .disabled(isWorking || pem == nil || keyId.count != 10 || teamId.count != 10)
          }.listRowBackground(Ink.card)
        }
      } else if let failure = store.failures[.push] { FailureView(failure: failure) { await store.read(.push) }.bare() } else { ProgressView().bare() }
    }
    .page().navigationTitle("Envois du serveur").toolbarTitleDisplayMode(.inline)
    .refreshable { await store.read(.push) }
    .fileImporter(isPresented: $isPicking, allowedContentTypes: [.init(filenameExtension: "p8") ?? .data, .data]) { result in
      guard let url = try? result.get() else { return }
      let opened = url.startAccessingSecurityScopedResource()
      defer { if opened { url.stopAccessingSecurityScopedResource() } }
      // Une clé pèse moins de 1 Kio : ne pas avaler n'importe quel fichier.
      guard let data = try? Data(contentsOf: url), data.count < 8192, let text = String(data: data, encoding: .utf8), text.contains("PRIVATE KEY") else { return model.trouble = Failure("bad_push_key") }
      pem = text
      // Apple nomme le fichier d'après l'identifiant de la clé.
      if keyId.isEmpty, let found = url.lastPathComponent.firstMatch(of: /AuthKey_([A-Z0-9]{10})/) { keyId = String(found.1) }
    }
  }

  private func save() {
    guard let pem else { return }
    change {
      try await store.api.setPushKey(PushKey(keyId: keyId.uppercased(), pem: pem, teamId: teamId.uppercased()))
      self.pem = nil
      await IslandKeeper.shared.register()
    }
  }

  private func test() {
    change {
      tested = try await store.api.testPush()
      if tested?.accepted == false { Haptics.failure() }
    }
  }

  private func change(_ action: @escaping () async throws -> Void) {
    Task {
      isWorking = true
      await model.attempt(action)
      await store.read(.push)
      isWorking = false
    }
  }
}

private struct LicensesView: View {
  var body: some View {
    ScrollView {
      Text((Bundle.main.url(forResource: "Licenses", withExtension: "txt").flatMap { try? String(contentsOf: $0, encoding: .utf8) }) ?? "indisponible")
        .font(.footnote.monospaced()).textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading).padding(20)
    }
    .background(Ink.page).navigationTitle("Licences").toolbarTitleDisplayMode(.inline)
  }
}
