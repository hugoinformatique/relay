import PhotosUI
import RelayKit
import SwiftUI

/// Images jointes au message en cours, au-dessus du champ.
struct PictureRow: View {
  var pictures: [Picture]
  var remove: (Picture.ID) -> Void

  var body: some View {
    ScrollView(.horizontal) {
      HStack(spacing: 8) {
        ForEach(Array(pictures.enumerated()), id: \.element.id) { index, picture in
          Image(uiImage: picture.thumb).resizable().scaledToFill().frame(width: 64, height: 64).clipShape(.rect(cornerRadius: 14))
            .opacity(picture.saved == nil ? 0.5 : 1)
            .overlay { if picture.saved == nil { ProgressView() } }
            .accessibilityLabel(picture.saved == nil ? "Image \(index + 1), envoi en cours" : "Image \(index + 1)")
            .overlay(alignment: .topTrailing) {
              Button { remove(picture.id) } label: {
                Image(systemName: "xmark").font(.caption2.weight(.bold)).foregroundStyle(.white)
                  .frame(width: 22, height: 22).background(.black.opacity(0.6), in: .circle)
                  .padding(4).frame(width: 44, height: 44, alignment: .topTrailing).contentShape(.rect)
              }
              .buttonStyle(.plain).accessibilityLabel("Retirer l’image \(index + 1)")
            }
            .transition(.scale(scale: 0.8).combined(with: .opacity))
        }
      }
      .padding(.horizontal, 10)
    }
    .scrollIndicators(.hidden)
    .padding(.top, 10)
  }
}

/// Joindre une image : la photothèque, l'appareil photo ou ce qui vient d'être copié.
struct PictureMenu: View {
  @Environment(AppModel.self) private var model
  @Environment(\.scenePhase) private var phase
  var conversation: Conversation
  /// Absent : le serveur ne garde pas de demandes.
  var prompts: (() -> Void)?
  @State private var isChoosing = false
  @State private var isShooting = false
  @State private var hasCopied = false
  @State private var chosen: [PhotosPickerItem] = []

  private var room: Int { Picture.most - conversation.pictures.count }

  var body: some View {
    Menu {
      if let prompts { Button("Demandes enregistrées", systemImage: "bookmark") { prompts() } }
      Group {
        Button("Choisir des photos", systemImage: "photo.on.rectangle") { isChoosing = true }
        if UIImagePickerController.isSourceTypeAvailable(.camera) { Button("Prendre une photo", systemImage: "camera") { isShooting = true } }
        if hasCopied { Button("Coller l’image", systemImage: "doc.on.clipboard") { paste() } }
      }
      .disabled(room <= 0)
    } label: {
      Image(systemName: "plus").font(.body.weight(.semibold)).frame(width: 50, height: 50).contentShape(.circle)
    }
    .buttonStyle(.plain)
    .accessibilityLabel("Ajouter")
    .photosPicker(isPresented: $isChoosing, selection: $chosen, maxSelectionCount: max(1, room), selectionBehavior: .ordered, matching: .images)
    .onChange(of: chosen) { _, items in
      guard !items.isEmpty else { return }
      chosen = []
      // L'une après l'autre : elles gardent l'ordre choisi.
      Task { for item in items { await attach { try await item.loadTransferable(type: Data.self) } } }
    }
    .fullScreenCover(isPresented: $isShooting) {
      Camera { photo in Task { await attach { try await PictureFile.data(of: photo) } } }.ignoresSafeArea()
    }
    .onChange(of: phase, initial: true) { hasCopied = UIPasteboard.general.hasImages }
    .onReceive(NotificationCenter.default.publisher(for: UIPasteboard.changedNotification)) { _ in hasCopied = UIPasteboard.general.hasImages }
  }

  private func paste() {
    guard let image = UIPasteboard.general.image else { return }
    Task { await attach { image.pngData() } }
  }

  private func attach(_ load: () async throws -> Data?) async {
    await model.attempt {
      guard let data = try await load() else { throw Failure("invalid_image") }
      try await conversation.attach(data)
    }
  }
}

private struct Camera: UIViewControllerRepresentable {
  @Environment(\.dismiss) private var dismiss
  var taken: (UIImage) -> Void

  func makeUIViewController(context: Context) -> UIImagePickerController {
    let camera = UIImagePickerController()
    camera.sourceType = .camera
    camera.delegate = context.coordinator
    return camera
  }
  func updateUIViewController(_ camera: UIImagePickerController, context: Context) {}
  func makeCoordinator() -> Coordinator { Coordinator(self) }

  final class Coordinator: NSObject, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
    let camera: Camera
    init(_ camera: Camera) { self.camera = camera }

    func imagePickerController(_ picker: UIImagePickerController, didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]) {
      if let photo = info[.originalImage] as? UIImage { camera.taken(photo) }
      camera.dismiss()
    }
    func imagePickerControllerDidCancel(_ picker: UIImagePickerController) { camera.dismiss() }
  }
}
