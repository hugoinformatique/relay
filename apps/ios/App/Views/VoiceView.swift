import RelayKit
import SwiftUI

extension VoiceService {
  var label: String {
    switch self {
    case .openai: "OpenAI"
    case .groq: "Groq"
    case .wispr: "Wispr Flow"
    case .own: "Mon serveur"
    case .unknown: "Autre service"
    }
  }

  /// Où créer une clé. Wispr Flow n'en ouvre pas à tout le monde.
  fileprivate var keys: URL? {
    switch self {
    case .openai: URL(string: "https://platform.openai.com/api-keys")
    case .groq: URL(string: "https://console.groq.com/keys")
    case .wispr, .own, .unknown: nil
    }
  }
}

/// Choix du service qui transcrit la voix, partagé avec l'app Mac. Il est essayé avant d'être enregistré.
struct VoiceView: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @State private var status: VoiceStatus?
  @State private var failure: Failure?
  @State private var service: VoiceService?
  @State private var url = ""
  @State private var key = ""
  @State private var name = ""
  @State private var language = "fr"
  @State private var isWorking = false

  private static let languages = ["fr", "en", "es", "de", "it", "pt", "nl"]
  private var isKept: Bool { status?.voice?.service == service && status?.voice?.hasKey == true }
  private var isReady: Bool {
    switch service {
    case nil: status?.voice != nil
    case .own: !url.trimmingCharacters(in: .whitespaces).isEmpty
    default: isKept || !key.isEmpty
    }
  }

  var body: some View {
    List {
      Loaded(value: status, failure: failure, retry: read) { _ in
        Section {
          Picker("Transcription", selection: $service) {
            Text("Cet iPhone").tag(VoiceService?.none)
            ForEach([VoiceService.openai, .groq, .wispr, .own], id: \.self) { Text($0.label).tag(Optional($0)) }
          }
          .pickerStyle(.inline).labelsHidden()
        } footer: { Note(explanation) }.listRowBackground(Ink.card)

        if let service {
          Section {
            if service == .own {
              TextField("Adresse", text: $url, prompt: .hint("http://127.0.0.1:8080")).keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
              TextField("Modèle", text: $name, prompt: .hint("Modèle (facultatif)")).textInputAutocapitalization(.never).autocorrectionDisabled()
            }
            SecureField("Clé d’API", text: $key, prompt: .hint(isKept ? "Clé déjà enregistrée" : service == .own ? "Clé (facultative)" : "Clé d’API"))
            if let page = service.keys, !isKept { Link("Créer une clé chez \(service.label)", destination: page) }
            Picker("Langue parlée", selection: $language) {
              Text("Reconnue seule").tag("")
              ForEach(Self.languages + (Self.languages.contains(language) || language.isEmpty ? [] : [language]), id: \.self) { code in
                Text(Locale(identifier: "fr").localizedString(forLanguageCode: code)?.capitalized ?? code).tag(code)
              }
            }
          } footer: { Note(hint(service)) }.listRowBackground(Ink.card)
        }
        Section {
          Button { save() } label: { if isWorking { ProgressView() } else { Text(service == nil ? "Enregistrer" : "Essayer et enregistrer") } }
            .disabled(isWorking || !isReady)
        }.listRowBackground(Ink.card)
      }
    }
    .page().navigationTitle("Dictée").toolbarTitleDisplayMode(.inline)
    .onChange(of: service) { key = "" }
    .task { await read() }
  }

  private var explanation: String {
    switch service {
    case nil: "Votre iPhone transcrit seul, sans rien envoyer. L’app Mac, elle, a besoin d’un service."
    case .own: "Votre voix ne va qu’à cette adresse. Convient à whisper.cpp, faster-whisper, LocalAI et à tout service compatible avec l’API d’OpenAI."
    default: "Votre voix passe par votre serveur, puis part vers ce service, qui la transcrit et facture l’usage à votre compte. Relay ne garde pas l’enregistrement."
    }
  }

  private func hint(_ service: VoiceService) -> String {
    switch service {
    case .own: "L’adresse est vue depuis votre serveur. S’il transcrit lui-même : http://127.0.0.1:8080."
    case .wispr: "Wispr Flow accorde ses clés d’API sur demande. L’abonnement à son app n’en donne pas."
    default: "La clé reste sur votre serveur et ne se relit pas."
    }
  }

  private func read() async {
    do { adopt(try await store.api.voice()) } catch { failure = error as? Failure ?? .offline }
  }

  private func adopt(_ next: VoiceStatus) {
    status = next
    failure = nil
    key = ""
    service = next.voice?.service
    guard let voice = next.voice else { return }
    language = voice.language ?? ""
    if voice.service == .own { (url, name) = (voice.url, voice.model ?? "") }
  }

  private func save() {
    Task {
      isWorking = true
      defer { isWorking = false }
      let next = await model.attempt {
        guard let service else { return try await store.api.removeVoice() }
        let isOwn = service == .own
        func filled(_ text: String) -> String? { text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? nil : text.trimmingCharacters(in: .whitespacesAndNewlines) }
        return try await store.api.set(voice: SetVoice(key: filled(key), language: filled(language), model: isOwn ? filled(name) : nil, service: service, url: isOwn ? filled(url) : nil))
      }
      guard let next else { return }
      adopt(next)
      Haptics.drop()
    }
  }
}
