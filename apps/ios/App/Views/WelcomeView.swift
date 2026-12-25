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
        VStack(alignment: .leading, spacing: 16) {
          Step(number: 1, text: "Installez Tailscale sur cet iPhone, avec le même compte que le serveur.")
          Step(number: 2, text: "Tapez relay-agent pair dans un terminal du serveur. Ou, dans Relay sur le Mac : Réglages, Appareils autorisés, Ajouter un iPhone.")
          Step(number: 3, text: "Scannez le code affiché.")
        }
        .padding(20).frame(maxWidth: .infinity, alignment: .leading).card(26)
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

  private struct Step: View {
    var number: Int
    var text: String
    var body: some View {
      HStack(alignment: .firstTextBaseline, spacing: 12) {
        Text("\(number)").font(.headline).monospacedDigit().foregroundStyle(Ink.accent)
        Text(text)
      }
      .accessibilityElement(children: .combine)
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
  @State private var isLinking = false
  @State private var failure: Failure?

  var body: some View {
    VStack(alignment: .leading, spacing: 20) {
      DropMark(mood: .working, size: 48)
      VStack(alignment: .leading, spacing: 8) {
        Text("Relier cet iPhone à \(link.name)").font(.title.weight(.bold)).fixedSize(horizontal: false, vertical: true)
        Text("Il pourra ouvrir des terminaux, répondre aux agents et lire vos projets sur ce serveur. L’accès se retire à tout moment, depuis le Mac ou un autre appareil autorisé.").foregroundStyle(Ink.soft)
      }
      Text("\(link.host), port \(String(link.port))").font(.footnote.monospaced()).foregroundStyle(Ink.soft)
      if let failure { FailureView(failure: failure) }
      Spacer(minLength: 0)
      VStack(spacing: 10) {
        Button { Task { await claim() } } label: { if isLinking { ProgressView().frame(maxWidth: .infinity) } else { Text("Relier").frame(maxWidth: .infinity) } }
          .prominent().disabled(isLinking)
        Button { dismiss() } label: { Text("Annuler").frame(maxWidth: .infinity) }.buttonStyle(.glass).disabled(isLinking)
      }
      .controlSize(.extraLarge)
    }
    .padding(24).padding(.top, 12)
    .background(Ink.page)
    .presentationDetents([.large])
    .interactiveDismissDisabled(isLinking)
  }

  private func claim() async {
    (isLinking, failure) = (true, nil)
    defer { isLinking = false }
    do {
      // Sans jeton : seul le code du QR donne droit à un accès, et le certificat est déjà connu.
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
