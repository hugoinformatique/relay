import RelayKit
import SwiftUI

/// Ce que montrait l'app en développement au moment de la capture.
nonisolated struct Capture: Identifiable, Sendable {
  let id = UUID()
  var image: UIImage
  /// Le chemin seul : ni adresse ni paramètres.
  var page: String
  /// En points, la taille que la page voit.
  var screen: CGSize

  var pixels: CGSize { CGSize(width: image.size.width * image.scale, height: image.size.height * image.scale) }
}

/// Dessiner sur la capture et dire ce qui ne va pas, avant de l'envoyer à l'agent.
struct AnnotateView: View {
  @Environment(AppModel.self) private var model
  @Environment(\.dismiss) private var dismiss
  @Environment(\.scenePhase) private var phase
  @Environment(\.accessibilityReduceMotion) private var still
  @Environment(\.dynamicTypeSize) private var size
  var visit: SiteVisit
  var capture: Capture
  /// La capture est chez cet agent.
  var shown: (Session) -> Void
  /// En pixels de l'image, dans l'ordre où ils ont été tracés.
  @State private var strokes: [[CGPoint]] = []
  @State private var drawing: [CGPoint] = []
  @State private var framing: Framing
  @State private var note = ""
  @State private var chosen: String?
  @State private var isSending = false
  @State private var isLeaving = false
  @State private var dictation = Dictation()
  @FocusState private var isWriting: Bool
  @Namespace private var glass

  init(visit: SiteVisit, capture: Capture, shown: @escaping (Session) -> Void) {
    (self.visit, self.capture, self.shown) = (visit, capture, shown)
    _framing = State(initialValue: Framing(image: capture.pixels))
  }

  private var sessions: [Session] { visit.listeners }
  private var session: Session? { sessions.first { $0.id == chosen } ?? sessions.first }
  private var hasWork: Bool { !strokes.isEmpty || !note.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }

  var body: some View {
    NavigationStack {
      sheet
        .padding(.horizontal, 12).padding(.vertical, 8)
        .background(Ink.page)
        .safeAreaBar(edge: .bottom, spacing: 0) { bar }
        .navigationTitle("Annoter")
        .toolbarTitleDisplayMode(.inline)
        .toolbar {
          ToolbarItem(placement: .cancellationAction) { Button("Fermer", systemImage: "xmark") { if hasWork || dictation.isActive { isLeaving = true } else { dismiss() } }.disabled(isSending) }
          ToolbarItemGroup(placement: .topBarTrailing) {
            Button("Annuler le dernier trait", systemImage: "arrow.uturn.backward") { _ = strokes.popLast() }.disabled(strokes.isEmpty)
            Button("Tout effacer", systemImage: "trash") { strokes = [] }.disabled(strokes.isEmpty)
          }
        }
        .confirmationDialog("Abandonner cette annotation ?", isPresented: $isLeaving, titleVisibility: .visible) {
          Button("Abandonner", role: .destructive) {
            dictation.cancel()
            dismiss()
          }
        }
    }
    // La bannière de l'app reste derrière cet écran.
    .overlay(alignment: .top) { TroubleBanner() }
    .onChange(of: phase) { if phase == .background { dictation.finish(visit.store, write: add) } }
    .onDisappear { dictation.cancel() }
  }

  private var sheet: some View {
    Canvas { context, _ in
      let place = framing.rect
      context.draw(Image(uiImage: capture.image), in: place)
      context.translateBy(x: place.minX, y: place.minY)
      context.scaleBy(x: framing.scale, y: framing.scale)
      let width = Annotation.width(over: framing.image)
      for stroke in strokes + [drawing] where !stroke.isEmpty {
        for layer in Stroke.layers(width) { context.stroke(Stroke.path(stroke), with: .color(Color(uiColor: layer.color)), style: StrokeStyle(lineWidth: layer.width, lineCap: .round, lineJoin: .round)) }
      }
    }
    .onGeometryChange(for: CGSize.self) { $0.size } action: { framing.fit(in: $0) }
    .overlay {
      Fingers { point, start in
        if let start { drawing = [framing.pixel(at: start)] }
        drawing.append(framing.pixel(at: point))
      } lifted: { kept in
        if kept, !drawing.isEmpty { strokes.append(drawing) }
        drawing = []
      } moved: { delta in
        framing.move(by: delta)
      } pinched: { factor, anchor in
        framing.magnify(by: factor, around: anchor)
      }
    }
    .clipped()
    .accessibilityElement()
    .accessibilityLabel("Capture de la page \(capture.page)")
    .accessibilityValue((strokes.isEmpty ? "Aucun trait" : Format.plural(strokes.count, "trait", "traits")) + (framing.zoom > 1.05 ? ", agrandie" : ""))
    .accessibilityHint("Se dessine avec un doigt, s’agrandit et se déplace avec deux")
    .accessibilityAddTraits(.isImage)
    .accessibilityIdentifier("annotation")
  }

  private var bar: some View {
    VStack(alignment: .leading, spacing: 8) {
      if sessions.count > 1, let session {
        Menu {
          Picker("Agent", selection: Binding { session.id } set: { chosen = $0 }) { ForEach(sessions) { Text($0.name).tag($0.id) } }
        } label: {
          HStack(spacing: 6) {
            Text("Pour \(session.name)").lineLimit(1)
            Image(systemName: "chevron.up.chevron.down").font(.caption.weight(.semibold)).foregroundStyle(Ink.soft)
          }
          .font(.subheadline.weight(.medium)).foregroundStyle(Color.primary)
          .padding(.horizontal, 16).frame(minHeight: 44).contentShape(.capsule)
        }
        .glassEffect(.regular.interactive(), in: .capsule)
      }
      GlassEffectContainer(spacing: 8) {
        if dictation.isActive {
          DictationBar(dictation: dictation, glass: glass) { dictation.finish(visit.store, write: add) } retry: { dictation.transcribe(visit.store, write: add) }
        } else { field }
      }
    }
    .padding(.horizontal, 12).padding(.vertical, 8)
    .animation(still ? nil : .snappy(duration: 0.25), value: dictation.step)
  }

  private var field: some View {
    HStack(alignment: .bottom, spacing: 8) {
      HStack(alignment: .bottom, spacing: 0) {
        TextField("Remarque", text: $note, prompt: .hint(size.isAccessibilitySize ? "Remarque" : "Une remarque, facultative"), axis: .vertical)
          .lineLimit(1...4).focused($isWriting)
          .padding(.leading, 18).padding(.vertical, 13)
          .frame(minHeight: 50)
          .accessibilityLabel("Remarque")
        Button {
          isWriting = false
          dictation.start(visit.store, write: add)
        } label: { Image(systemName: "mic").font(.body.weight(.medium)).frame(width: 48, height: 50).contentShape(.rect) }
          .buttonStyle(.plain).accessibilityLabel("Dicter la remarque")
      }
      .glassEffect(.regular.interactive(), in: .rect(cornerRadius: 25))
      .glassEffectID("field", in: glass)
      Button(action: send) {
        Group { if isSending { ProgressView() } else { Image(systemName: "arrow.up").font(.body.weight(.bold)).foregroundStyle(Ink.card) } }
          .frame(width: 50, height: 50)
      }
      .glassEffect(.regular.tint(Ink.accent).interactive(), in: .circle)
      .glassEffectID("action", in: glass)
      .buttonStyle(.plain)
      .disabled(isSending || session == nil)
      .accessibilityLabel("Envoyer")
    }
  }

  private func add(_ spoken: String) {
    note = note.isEmpty || note.last?.isWhitespace == true ? note + spoken : "\(note) \(spoken)"
  }

  private func send() {
    guard let session, !isSending else { return }
    isSending = true
    isWriting = false
    let text = Annotation.message(note: note, page: capture.page, screen: capture.screen, isDrawn: !strokes.isEmpty)
    Task {
      defer { isSending = false }
      // Un envoi manqué laisse tout à l'écran : le dessin ne se refait pas.
      guard let sent = await model.attempt({ try await visit.show(Stroke.burn(strokes, into: capture), saying: text, to: session) }) else { return }
      if !sent { model.trouble = Failure("request_pending") }
      Haptics.drop()
      shown(session)
    }
  }
}

/// Un trait rouge à liseré blanc : il se voit sur une page claire comme sur une page sombre.
private nonisolated enum Stroke {
  static func layers(_ width: Double) -> [(color: UIColor, width: Double)] {
    [(.white, width * 1.9), (UIColor(red: 0.96, green: 0.11, blue: 0.29, alpha: 1), width)]
  }

  static func path(_ points: [CGPoint]) -> Path {
    var path = Path()
    guard let first = points.first else { return path }
    path.move(to: first)
    for point in points.count > 1 ? Array(points.dropFirst()) : [first] { path.addLine(to: point) }
    return path
  }

  /// Les traits fondus dans la capture, à sa vraie résolution.
  @concurrent static func burn(_ strokes: [[CGPoint]], into capture: Capture) async -> Data {
    let pixels = capture.pixels
    let format = UIGraphicsImageRendererFormat()
    (format.scale, format.opaque) = (1, true)
    return UIGraphicsImageRenderer(size: pixels, format: format).pngData { page in
      capture.image.draw(in: CGRect(origin: .zero, size: pixels))
      let context = page.cgContext
      context.setLineCap(.round)
      context.setLineJoin(.round)
      for stroke in strokes {
        for layer in layers(Annotation.width(over: pixels)) {
          context.addPath(path(stroke).cgPath)
          context.setStrokeColor(layer.color.cgColor)
          context.setLineWidth(layer.width)
          context.strokePath()
        }
      }
    }
  }
}

/// Un doigt dessine, deux agrandissent et déplacent : SwiftUI seul ne sait pas compter les doigts.
private struct Fingers: UIViewRepresentable {
  /// Le point atteint ; au début d'un trait, aussi celui où le doigt s'est posé.
  var drew: (CGPoint, CGPoint?) -> Void
  /// Faux quand un deuxième doigt arrive : ce n'était pas un trait.
  var lifted: (Bool) -> Void
  var moved: (CGSize) -> Void
  var pinched: (Double, CGPoint) -> Void

  func makeCoordinator() -> Coordinator { Coordinator(self) }

  func makeUIView(context: Context) -> UIView {
    let view = UIView()
    view.isMultipleTouchEnabled = true
    let one = UIPanGestureRecognizer(target: context.coordinator, action: #selector(Coordinator.draw))
    one.maximumNumberOfTouches = 1
    let two = UIPanGestureRecognizer(target: context.coordinator, action: #selector(Coordinator.move))
    two.minimumNumberOfTouches = 2
    let pinch = UIPinchGestureRecognizer(target: context.coordinator, action: #selector(Coordinator.pinch))
    for gesture in [one, two, pinch] {
      gesture.delegate = context.coordinator
      view.addGestureRecognizer(gesture)
    }
    context.coordinator.one = one
    return view
  }

  func updateUIView(_ view: UIView, context: Context) { context.coordinator.fingers = self }

  final class Coordinator: NSObject, UIGestureRecognizerDelegate {
    var fingers: Fingers
    weak var one: UIPanGestureRecognizer?
    init(_ fingers: Fingers) { self.fingers = fingers }

    func gestureRecognizer(_ gesture: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool {
      gesture.view === other.view
    }

    @objc func draw(_ pan: UIPanGestureRecognizer) {
      let point = pan.location(in: pan.view)
      switch pan.state {
      case .began:
        // iOS ne reconnaît le geste qu'après quelques points : le trait part d'où le doigt s'est posé.
        let past = pan.translation(in: pan.view)
        fingers.drew(point, CGPoint(x: point.x - past.x, y: point.y - past.y))
      case .changed: fingers.drew(point, nil)
      case .ended: fingers.lifted(true)
      case .cancelled, .failed: fingers.lifted(false)
      default: break
      }
    }

    /// Le trait commencé par le premier doigt est abandonné.
    private func drop() {
      one?.isEnabled = false
      one?.isEnabled = true
    }

    @objc func move(_ pan: UIPanGestureRecognizer) {
      if pan.state == .began { drop() }
      let delta = pan.translation(in: pan.view)
      pan.setTranslation(.zero, in: pan.view)
      fingers.moved(CGSize(width: delta.x, height: delta.y))
    }

    @objc func pinch(_ pinch: UIPinchGestureRecognizer) {
      if pinch.state == .began { drop() }
      guard pinch.state == .changed else { return }
      fingers.pinched(pinch.scale, pinch.location(in: pinch.view))
      pinch.scale = 1
    }
  }
}
