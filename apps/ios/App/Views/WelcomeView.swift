import RelayKit
import SwiftUI
import VisionKit

/// Premier lancement : relier un serveur, ou essayer sans rien relier.
struct WelcomeView: View {
  @Environment(AppModel.self) private var model

  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 28) {
        DropMark(mood: .working, size: 64).padding(.top, 72)
        VStack(alignment: .leading, spacing: 10) {
          Text("Vos agents travaillent, vous gardez la main").font(.largeTitle.weight(.bold)).fixedSize(horizontal: false, vertical: true)
          Text("Relay montre ce que font Claude Code et Codex sur votre serveur, et vous laisse répondre d’un geste.").font(.title3).foregroundStyle(Ink.soft)
        }
        Search()
        VStack(alignment: .leading, spacing: 6) {
          Text("Il ne le trouve pas ?").font(.headline)
          Text("Tapez relay-agent pair dans un terminal du serveur. Ou, dans Relay sur le Mac : Réglages, Appareils autorisés, Ajouter un iPhone. Puis scannez le code affiché.").foregroundStyle(Ink.soft)
        }
      }
      .padding(.horizontal, 22).padding(.bottom, 24)
    }
    .scrollBounceBehavior(.basedOnSize)
    .background(Ink.page)
    .safeAreaBar(edge: .bottom) {
      VStack(spacing: 10) {
        Button { model.sheet = .scanner } label: { Text("Scanner le code").frame(maxWidth: .infinity) }.prominent()
        Button { model.open(.demo) } label: { Text("Essayer la démonstration").frame(maxWidth: .infinity) }.buttonStyle(.glass)
      }
      .controlSize(.extraLarge).padding(.horizontal, 22).padding(.vertical, 12)
    }
  }

  /// Ce que l'app fait pour trouver le serveur, et ceux qu'elle a trouvés.
  private struct Search: View {
    @Environment(AppModel.self) private var model
    private var doorbell: Doorbell { model.doorbell }

    var body: some View {
      VStack(alignment: .leading, spacing: 14) {
        if !doorbell.offers.isEmpty {
          Text(doorbell.offers.count == 1 ? "Serveur trouvé" : "Serveurs trouvés").font(.headline)
          ForEach(doorbell.offers, id: \.fingerprint) { link in
            Button { model.sheet = .found(link) } label: {
              HStack {
                VStack(alignment: .leading, spacing: 1) {
                  Text(link.name).foregroundStyle(.primary)
                  Text(link.host).font(.caption.monospaced()).foregroundStyle(Ink.soft)
                }
                Spacer()
                Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(Ink.soft)
              }
              .frame(minHeight: 44).contentShape(.rect)
            }
            .buttonStyle(.plain)
          }
        } else if doorbell.state == .noTailscale {
          Text("Connectez Tailscale sur cet iPhone").font(.headline)
          Text("Avec le même compte que le serveur. Relay le trouvera ensuite tout seul.").foregroundStyle(Ink.soft)
          Button("Ouvrir Tailscale") { Task { await openTailscale() } }.buttonStyle(.glass).controlSize(.large)
        } else {
          HStack(spacing: 12) {
            ProgressView()
            Text("Relay cherche votre serveur").font(.headline)
          }
          .accessibilityElement(children: .combine)
          Text("Cela peut prendre une minute s’il est déjà configuré avec l’app Mac. Laissez cet écran ouvert.").foregroundStyle(Ink.soft)
        }
      }
      .padding(20).frame(maxWidth: .infinity, alignment: .leading).card(26)
      .animation(.snappy, value: doorbell.offers)
      .animation(.snappy, value: doorbell.state)
    }

    private func openTailscale() async {
      guard let app = URL(string: "tailscale://"), let store = URL(string: "https://apps.apple.com/app/tailscale/id1470499037") else { return }
      if await !UIApplication.shared.open(app) { await UIApplication.shared.open(store) }
    }
  }
}

struct ScannerView: View {
  @Environment(AppModel.self) private var model
  @Environment(\.dismiss) private var dismiss
  @State private var refusal: Failure?

  var body: some View {
    NavigationStack {
      ZStack {
        if DataScannerViewController.isSupported, DataScannerViewController.isAvailable { Scanner { read($0) }.ignoresSafeArea() } else {
          VStack(alignment: .leading, spacing: 8) {
            Text("L’appareil photo n’est pas disponible").font(.headline)
            Text("Autorisez-le dans Réglages, Relay. Vous pouvez aussi copier le lien affiché sous le code, puis le coller ici.").foregroundStyle(Ink.soft)
          }
          .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading).padding(24).background(Ink.page)
        }
      }
      .safeAreaBar(edge: .bottom) {
        VStack(spacing: 12) {
          if let refusal {
            VStack(spacing: 2) {
              Text(refusal.what).font(.subheadline.weight(.semibold))
              Text(refusal.fix).font(.footnote).foregroundStyle(Ink.soft).multilineTextAlignment(.center)
            }
            .padding(14).glassEffect(.regular, in: .rect(cornerRadius: 22))
          }
          PasteButton(payloadType: String.self) { texts in if let text = texts.first { Task { @MainActor in read(text) } } }
            .buttonBorderShape(.capsule).controlSize(.large)
        }
        .padding(16)
      }
      .navigationTitle("Scanner le code").toolbarTitleDisplayMode(.inline)
      .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Fermer", systemImage: "xmark") { dismiss() } } }
    }
  }

  private func read(_ text: String) {
    do throws(PairingLink.Refusal) {
      let link = try PairingLink(text)
      Haptics.notch()
      model.sheet = .pairing(link)
    } catch {
      let next = Failure(pairing: error)
      if next != refusal { Haptics.failure() }
      withAnimation(.snappy) { refusal = next }
    }
  }
}

private struct Scanner: UIViewControllerRepresentable {
  var found: (String) -> Void

  func makeCoordinator() -> Coordinator { Coordinator(found) }

  func makeUIViewController(context: Context) -> DataScannerViewController {
    let scanner = DataScannerViewController(recognizedDataTypes: [.barcode(symbologies: [.qr])], qualityLevel: .balanced, isHighlightingEnabled: true)
    scanner.delegate = context.coordinator
    try? scanner.startScanning()
    return scanner
  }

  func updateUIViewController(_ scanner: DataScannerViewController, context: Context) {}
  static func dismantleUIViewController(_ scanner: DataScannerViewController, coordinator: Coordinator) { scanner.stopScanning() }

  final class Coordinator: NSObject, DataScannerViewControllerDelegate {
    private let found: (String) -> Void
    init(_ found: @escaping (String) -> Void) { self.found = found }

    func dataScanner(_ scanner: DataScannerViewController, didAdd items: [RecognizedItem], allItems: [RecognizedItem]) {
      for case .barcode(let code) in items { if let text = code.payloadStringValue { return found(text) } }
    }
  }
}

/// Dernier regard avant de relier : quel serveur, et ce que cela permet.
struct PairingView: View {
  @Environment(AppModel.self) private var model
  @Environment(\.dismiss) private var dismiss
  var link: PairingLink
  /// Le serveur s'est présenté de lui-même : l'utilisateur doit le reconnaître.
  var isFound: Bool
  @State private var isLinking = false
  @State private var failure: Failure?

  var body: some View {
    VStack(alignment: .leading, spacing: 20) {
      DropMark(mood: .working, size: 48)
      VStack(alignment: .leading, spacing: 8) {
        Text(isFound ? "Est-ce bien votre serveur ?" : "Relier cet iPhone à \(link.name)").font(.title.weight(.bold)).fixedSize(horizontal: false, vertical: true)
        Text("Cet iPhone pourra ouvrir des terminaux, répondre aux agents et lire vos projets sur ce serveur. L’accès se retire à tout moment, depuis le Mac ou un autre appareil autorisé.").foregroundStyle(Ink.soft)
      }
      VStack(alignment: .leading, spacing: 2) {
        if isFound { Text(link.name).font(.title3.weight(.semibold)) }
        Text("\(link.host), port \(String(link.port))").font(.footnote.monospaced()).foregroundStyle(Ink.soft)
      }
      .accessibilityElement(children: .combine)
      if let failure { FailureView(failure: failure) }
      Spacer(minLength: 0)
      VStack(spacing: 10) {
        Button { Task { await claim() } } label: { if isLinking { ProgressView().frame(maxWidth: .infinity) } else { Text(isFound ? "Oui, relier" : "Relier").frame(maxWidth: .infinity) } }
          .prominent().disabled(isLinking)
        Button { dismiss() } label: { Text(isFound ? "Ce n’est pas lui" : "Annuler").frame(maxWidth: .infinity) }.buttonStyle(.glass).disabled(isLinking)
      }
      .controlSize(.extraLarge)
    }
    .padding(24).padding(.top, 12)
    .background(Ink.page)
    .presentationDetents([.large])
    .interactiveDismissDisabled(isLinking)
    // Refermée d'un geste ou d'un bouton, elle ne doit pas se rouvrir au prochain appel du serveur.
    .onDisappear { if isFound { model.doorbell.decline(link) } }
  }

  private func claim() async {
    (isLinking, failure) = (true, nil)
    defer { isLinking = false }
    // Le serveur renouvelle son code pendant que l'on hésite.
    let link = isFound ? model.doorbell.latest(link) : link
    do {
      // Sans jeton : seul le code du lien donne droit à un accès, et le certificat est déjà connu.
      let wire = PinnedWire(host: link.host, port: link.port, fingerprint: link.fingerprint, token: nil)
      let access = try await RelayAPI(wire).claim(code: link.code, device: UIDevice.current.name)
      let server = Server(id: access.deviceId, name: link.name, host: link.host, port: link.port, fingerprint: link.fingerprint)
      try Vault.add(server, Secrets(token: access.token, sealKey: Seal.newKey()))
      Haptics.drop()
      model.added(server)
      dismiss()
      if await AppDelegate.askPermission() { await IslandKeeper.shared.register() }
    } catch {
      Haptics.failure()
      withAnimation(.snappy) { failure = error as? Failure ?? .offline }
    }
  }
}
