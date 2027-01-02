import MerjaKit
import SwiftUI
import UserNotifications
import WidgetKit

struct SettingsView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store: ServerStore?
  @Environment(\.dismiss) private var dismiss
  @Environment(\.openURL) private var openURL
  @Environment(\.scenePhase) private var phase
  @AppStorage(NotifyMode.key, store: Vault.shared) private var mode = NotifyMode.always
  @AppStorage(Choice.island, store: Vault.shared) private var island = true
  @AppStorage(Choice.asks, store: Vault.shared) private var asks = true
  @AppStorage(Choice.done, store: Vault.shared) private var done = true
  @AppStorage(Choice.limits, store: Vault.shared) private var limits = true
  @AppStorage(Choice.faceForApproval, store: Vault.shared) private var face = false
  @AppStorage(LockChoice.key, store: Vault.shared) private var lock = false
  @State private var permission: UNAuthorizationStatus?
  @State private var isUrgencyOff = false
  @State private var areActivitiesOff = false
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

  /// Le numéro de compilation distingue deux essais TestFlight d'une même version.
  private var version: String {
    let read = { (key: String) in Bundle.main.object(forInfoDictionaryKey: key) as? String }
    guard let version = read("CFBundleShortVersionString") else { return tr("indisponible") }
    return read("CFBundleVersion").map { "\(version) (\($0))" } ?? version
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
            .swipeActions { Button(tr("Retirer"), systemImage: "trash") { removing = server }.tint(Ink.danger) }
          }
          Button(tr("Relier un serveur"), systemImage: "qrcode.viewfinder") { model.sheet = .scanner }
          Button(tr("Configurer un nouveau serveur"), systemImage: "server.rack") { model.configure() }
          if store?.server.isDemo == true { Button(tr("Quitter la démonstration"), systemImage: "arrow.uturn.backward") { Task { await model.remove(.demo) }; dismiss() } } else { Button(tr("Ouvrir la démonstration"), systemImage: "play.circle") { model.open(.demo); dismiss() } }
        } header: { SectionTitle(tr("Serveurs")) }.listRowBackground(Ink.card)

        if let store {
          Section {
            NavigationLink { ServerView() } label: { LabeledContent(tr("État du serveur"), value: store.desk.available.map { tr("Version \($0) disponible") } ?? "") }
            NavigationLink(tr("Outils IA")) { ToolsView() }
            if store.can("accounts") { NavigationLink(tr("Comptes")) { AccountsView() } }
            NavigationLink(tr("Skills")) { LibraryView() }
            NavigationLink(tr("MCP et consignes")) { ConfigView() }
            NavigationLink(tr("Dictée")) { VoiceView() }
            if store.can("prompts") { NavigationLink(tr("Demandes enregistrées")) { PromptSettingsView() } }
            NavigationLink(tr("Appareils autorisés")) { DevicesView() }
          } header: { SectionTitle(store.server.name) }.listRowBackground(Ink.card)
        }

        Section {
          Picker(tr("Mode"), selection: Binding { mode } set: { chosen in
            mode = chosen
            Task { await IslandKeeper.shared.apply(chosen) }
          }) {
            ForEach(NotifyMode.allCases, id: \.self) { Text($0.label).tag($0) }
          }
          .pickerStyle(.segmented)
          if permission == .denied {
            Button(tr("Autoriser dans les réglages d’iOS")) { openNotificationSettings() }
          } else if permission == .notDetermined { Button(tr("Autoriser les notifications")) { Task { _ = await AppDelegate.askPermission(); await look() } } }
          if mode != .never {
            if isUrgencyOff { Button(tr("Activer les notifications urgentes dans iOS")) { openNotificationSettings() } }
            if areActivitiesOff { Button(tr("Activer les activités en direct dans iOS")) { if let url = URL(string: UIApplication.openSettingsURLString) { openURL(url) } } }
            Toggle(tr("Île et écran verrouillé"), isOn: $island).tint(Ink.action)
            Toggle(tr("Un agent vous attend"), isOn: $asks).tint(Ink.action)
            Toggle(tr("Un agent a terminé"), isOn: $done).tint(Ink.action)
            Toggle(tr("Un compte atteint sa limite"), isOn: $limits).tint(Ink.action)
          }
          NavigationLink(tr("Sons")) { SoundsView() }
          if let store, !store.server.isDemo { NavigationLink { PushView() } label: { LabeledContent(tr("Envois du serveur"), value: Phone.pushEnvironment == nil ? tr("Indisponibles") : store.push.map(store.pushState) ?? "") } }
        } header: { SectionTitle(tr("Être prévenu")) } footer: { Note(explanation) }
          .listRowBackground(Ink.card)

        if store?.can("digest") == true || reminder {
          Section {
            Toggle(tr("Rappel quotidien"), isOn: $reminder).tint(Ink.action)
            if reminder { DatePicker(tr("Heure"), selection: reminderTime, displayedComponents: .hourAndMinute).environment(\.locale, Tongue.current.locale) }
          } footer: { Note(permission == .denied ? tr("Autorisez les notifications dans les réglages d’iOS pour recevoir ce rappel.") : tr("Une notification à l’heure choisie, pour relire la journée.")) }
            .listRowBackground(Ink.card)
        }

        Section {
          Toggle(tr("Face ID avant d’autoriser"), isOn: $face).tint(Ink.action)
          Toggle(tr("Verrouiller Merja"), isOn: $lock).tint(Ink.action)
        } header: { SectionTitle(tr("Protection")) } footer: { Note(tr("Avec Face ID, une autorisation se donne dans l’app seulement, plus depuis l’île, un widget ou une notification. Sur un iPhone verrouillé, iOS demande toujours de déverrouiller avant d’envoyer une réponse.")) }
          .listRowBackground(Ink.card)

        Section {
          LabeledContent(tr("Version"), value: version)
          if let next = model.update.available { Button(tr("Installer la version \(next.version)"), systemImage: "arrow.down.circle") { Task { await model.update.open() } } }
          NavigationLink(tr("Nouveautés")) { NewsView(releases: News.history).toolbarTitleDisplayMode(.inline) }
          Link(tr("Aide"), destination: MerjaPage.help)
          Link(tr("Politique de confidentialité"), destination: MerjaPage.privacy)
          Link(tr("Conditions d’utilisation"), destination: MerjaPage.terms)
          NavigationLink(tr("Licences")) { LicensesView() }
        } header: { SectionTitle("Merja") }.listRowBackground(Ink.card)
      }
      .page()
      .navigationTitle(tr("Réglages")).toolbarTitleDisplayMode(.inline)
      .toolbar { ToolbarItem(placement: .cancellationAction) { Button(tr("Fermer"), systemImage: "xmark") { dismiss() } } }
    }
    .task {
      await look()
      if let store, !store.server.isDemo { await store.read(.push) }
    }
    .onChange(of: phase) { if phase == .active { Task { await look() } } }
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
    .confirmationDialog(tr("Retirer « \(removing?.name ?? "") » ?"), isPresented: Binding { removing != nil } set: { if !$0 { removing = nil } }, titleVisibility: .visible, presenting: removing) { server in
      Button(tr("Retirer de cet iPhone"), role: .destructive) { Task { await model.remove(server); if model.store == nil { dismiss() } } }
    } message: { _ in Text(tr("Les sessions continuent sur le serveur. Pour revenir, il faudra scanner un nouveau code.")) }
  }

  private var explanation: String {
    // Un serveur d'avant ce mode ne sait pas réveiller l'app.
    if mode == .running, let store, !store.server.isDemo, store.health != nil, !store.can("push.when") {
      return tr("\(store.server.name) a un agent plus ancien : il ne vous prévient que quand Merja est à l’écran.")
    }
    return mode.explanation
  }

  private func openNotificationSettings() {
    if let url = URL(string: UIApplication.openNotificationSettingsURLString) { openURL(url) }
  }

  private func look() async {
    let settings = await UNUserNotificationCenter.current().notificationSettings()
    permission = settings.authorizationStatus
    model.notificationsDenied = settings.authorizationStatus == .denied
    isUrgencyOff = settings.timeSensitiveSetting == .disabled
    areActivitiesOff = await !Island.isAllowed()
  }
}

private struct ServerView: View {
  @Environment(ServerStore.self) private var store

  var body: some View {
    List {
      Loaded(value: store.health, failure: store.failures[.health], retry: { await store.read(.health) }) { health in
        Section {
          LabeledContent(tr("Machine"), value: health.host.hostname)
          LabeledContent(tr("Système"), value: health.host.os)
          LabeledContent(tr("Allumé depuis"), value: health.host.uptimeS.map(Self.lasting) ?? tr("indisponible"))
        }.listRowBackground(Ink.card)
        Section {
          Load(name: tr("Processeur"), part: health.cpuPercent.map { $0 / 100 }, words: health.cpuPercent.map(Format.percent) ?? tr("indisponible"))
          Load(name: tr("Mémoire"), capacity: health.memory)
          Load(name: tr("Disque"), capacity: health.disk)
        }.listRowBackground(Ink.card)
        AgentSection(health: health)
        NeedsNotice()
      }
    }
    .page().navigationTitle(tr("État du serveur")).toolbarTitleDisplayMode(.inline)
    .refreshable { await store.read(.health) }
    .task { await store.read(.needs) }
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
      words = capacity.map { tr("\(Format.gigabytes($0.availableBytes)) libres sur \(Format.gigabytes($0.totalBytes))") } ?? tr("indisponible")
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

private struct DevicesView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @State private var revoking: MerjaKit.Device?

  var body: some View {
    List {
      Loaded(value: store.devices, failure: store.failures[.devices], retry: { await store.read(.devices) }) { devices in
        Section {
          ForEach(devices) { device in
            VStack(alignment: .leading, spacing: 1) {
              Text(device.name)
              Text(device.current ? tr("Cet iPhone") : device.lastSeenMs.map { tr("Vu \(Format.when(ms: $0))") } ?? tr("Jamais utilisé")).font(.subheadline).foregroundStyle(Ink.soft)
            }
            .swipeActions { if !device.current { Button(tr("Révoquer"), systemImage: "xmark") { revoking = device }.tint(Ink.danger) } }
          }
        } footer: { Note(tr("Un appareil révoqué perd l’accès immédiatement.")) }.listRowBackground(Ink.card)
      }
    }
    .page().navigationTitle(tr("Appareils autorisés")).toolbarTitleDisplayMode(.inline)
    .task { await store.read(.devices) }
    .confirmationDialog(tr("Révoquer « \(revoking?.name ?? "") » ?"), isPresented: Binding { revoking != nil } set: { if !$0 { revoking = nil } }, titleVisibility: .visible, presenting: revoking) { device in
      Button(tr("Révoquer"), role: .destructive) { Task { await model.attempt { try await store.api.revoke(device: device.id); await store.read(.devices) } } }
    }
  }
}

/// Ce qui fait vivre l'île et les notifications quand l'app est fermée : le relais de Merja, ou la clé d'Apple du serveur.
private struct PushView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @State private var keyId = ""
  @State private var teamId = ""
  @State private var pem: String?
  @State private var isPicking = false
  @State private var isWorking = false
  @State private var tested: PushOutcome?

  private var sealTrail: String {
    guard let trail = Vault.shared.string(forKey: Vault.sealTrailKey) else { return tr("Aucune pour l’instant") }
    return Format.joined([trail, Format.when(ms: Vault.shared.integer(forKey: Vault.sealTrailAtKey) * 1000)])
  }

  var body: some View {
    List {
      if Phone.pushEnvironment == nil {
        Section { Text(tr("Cette copie de Merja a été signée sans le droit de recevoir des envois d’Apple, comme avec un compte Apple gratuit. L’île et les notifications ne vivent que lorsque l’app est ouverte.")) }.listRowBackground(Ink.card)
      } else if let push = store.push {
        switch store.pushPath(push) {
        case .key, .relay:
          Section {
            if let key = push.key {
              LabeledContent(tr("Clé"), value: key.keyId)
              LabeledContent(tr("Équipe"), value: key.teamId)
            } else { LabeledContent(tr("Passage"), value: tr("Relais de Merja")) }
            LabeledContent(tr("Cet iPhone"), value: push.registered ? tr("Inscrit") : tr("Pas encore inscrit"))
            if let last = push.last { LabeledContent(tr("Dernier envoi"), value: last.accepted ? tr("Accepté \(Format.when(ms: last.atMs))") : tr("Refusé \(Format.when(ms: last.atMs))")) }
          } footer: { if push.key == nil { Note(tr("Votre serveur chiffre chaque notification. Le relais la signe et la passe à Apple : il ne peut pas la lire et ne la garde pas.")) } }.listRowBackground(Ink.card)
          Section {
            Button(tr("Envoyer une notification d’essai")) { test() }.disabled(isWorking || !push.registered)
            if let tested, !tested.accepted { Text(tr("L’envoi a été refusé : \(tested.reason ?? tr("raison inconnue")).")).font(.subheadline).foregroundStyle(Ink.danger) }
            if push.key != nil {
              Button(tr("Retirer la clé du serveur"), role: .destructive) {
                change {
                  try await store.api.removePushKey()
                  await IslandKeeper.shared.register()
                }
              }.disabled(isWorking)
            }
          } footer: { if !push.registered { Note(tr("L’inscription se fait seule, dès qu’iOS a donné son jeton à Merja. Vérifiez que les notifications sont autorisées.")) } }.listRowBackground(Ink.card)
        case .waiting:
          Section {
            Text(tr("Le relais de Merja n’a pas encore répondu. Vos notifications arriveront app fermée dès qu’il l’aura fait."))
            Button { change { await IslandKeeper.shared.register() } } label: { if isWorking { ProgressView() } else { Text(tr("Réessayer")) } }.disabled(isWorking)
          }.listRowBackground(Ink.card)
        case .outdated:
          Section { Text(tr("L’agent de ce serveur est trop ancien pour vous prévenir app fermée. Mettez-le à jour depuis les réglages.")) }.listRowBackground(Ink.card)
        case .keyless:
          Section { Text(tr("Votre serveur écrit lui-même à Apple pour tenir l’île à jour. Il lui faut une clé d’envoi, créée une fois dans votre compte développeur : Certificates, Identifiers & Profiles, Keys, Apple Push Notifications service.")) }.listRowBackground(Ink.card)
          Section {
            Button(pem == nil ? tr("Choisir le fichier AuthKey.p8") : tr("Fichier choisi"), systemImage: pem == nil ? "doc.badge.plus" : "checkmark") { isPicking = true } // fr : « plus » est un nom de symbole
            TextField(tr("Identifiant de la clé (Key ID)"), text: $keyId).textInputAutocapitalization(.characters).autocorrectionDisabled()
            TextField(tr("Identifiant de l’équipe (Team ID)"), text: $teamId).textInputAutocapitalization(.characters).autocorrectionDisabled()
          } footer: { Note(tr("La clé part vers votre serveur par la connexion chiffrée et n’est pas gardée sur l’iPhone. Elle donne le droit d’envoyer des notifications à toutes vos apps : gardez-la sur un serveur de confiance.")) }.listRowBackground(Ink.card)
          Section {
            Button { save() } label: { if isWorking { ProgressView() } else { Text(tr("Enregistrer la clé")) } }
              .disabled(isWorking || pem == nil || keyId.count != 10 || teamId.count != 10)
          }.listRowBackground(Ink.card)
        }
      } else if let failure = store.failures[.push] { FailureView(failure: failure) { await store.read(.push) }.bare() } else { ProgressView().bare() }
      Section { Text(sealTrail).font(.subheadline) } header: { SectionTitle(tr("Dernière lecture par l’île ou une notification")) }.listRowBackground(Ink.card)
    }
    .page().navigationTitle(tr("Envois du serveur")).toolbarTitleDisplayMode(.inline)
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
      Text((Bundle.main.url(forResource: "Licenses", withExtension: "txt").flatMap { try? String(contentsOf: $0, encoding: .utf8) }) ?? tr("indisponible"))
        .font(.footnote.monospaced()).latin().textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading).padding(20)
    }
    .background(Ink.page).navigationTitle(tr("Licences")).toolbarTitleDisplayMode(.inline)
  }
}
