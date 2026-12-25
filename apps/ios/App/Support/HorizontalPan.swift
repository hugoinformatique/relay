import SwiftUI
import UIKit

/// Un glissement horizontal dans une liste qui défile : il ne prend la main que si le doigt part de côté.
struct HorizontalPan: UIGestureRecognizerRepresentable {
  var isEnabled = true
  var changed: (CGFloat) -> Void
  /// Décalage final et vitesse.
  var ended: (CGFloat, CGFloat) -> Void

  func makeCoordinator(converter: CoordinateSpaceConverter) -> Coordinator { Coordinator() }

  func makeUIGestureRecognizer(context: Context) -> UIPanGestureRecognizer {
    let pan = UIPanGestureRecognizer()
    pan.maximumNumberOfTouches = 1
    pan.delegate = context.coordinator
    pan.isEnabled = isEnabled
    return pan
  }

  func updateUIGestureRecognizer(_ recognizer: UIPanGestureRecognizer, context: Context) { recognizer.isEnabled = isEnabled }

  func handleUIGestureRecognizerAction(_ recognizer: UIPanGestureRecognizer, context: Context) {
    let shift = recognizer.translation(in: recognizer.view).x
    switch recognizer.state {
    case .began, .changed: changed(shift)
    case .ended: ended(shift, recognizer.velocity(in: recognizer.view).x)
    case .cancelled, .failed: ended(0, 0)
    default: break
    }
  }

  final class Coordinator: NSObject, UIGestureRecognizerDelegate {
    func gestureRecognizerShouldBegin(_ recognizer: UIGestureRecognizer) -> Bool {
      guard let pan = recognizer as? UIPanGestureRecognizer else { return true }
      let speed = pan.velocity(in: pan.view)
      return abs(speed.x) > abs(speed.y) * 1.3
    }
  }
}
