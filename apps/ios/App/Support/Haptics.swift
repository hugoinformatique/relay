import CoreHaptics
import UIKit

/// Le toucher de Relay. Un cran quand un geste devient décidé, une goutte quand une réponse part.
enum Haptics {
  private static let rigid = UIImpactFeedbackGenerator(style: .rigid)
  private static let soft = UIImpactFeedbackGenerator(style: .soft)
  private static let selection = UISelectionFeedbackGenerator()
  private static let notice = UINotificationFeedbackGenerator()

  static func ready() {
    rigid.prepare()
    selection.prepare()
  }

  /// Le geste a passé le cran : relâcher décide.
  static func notch() { rigid.impactOccurred(intensity: 0.9) }
  /// Il est revenu en arrière.
  static func release() { soft.impactOccurred(intensity: 0.5) }
  static func tick() {
    selection.selectionChanged()
    selection.prepare()
  }
  static func failure() { notice.notificationOccurred(.error) }
  static func warning() { notice.notificationOccurred(.warning) }

  private static let engine: CHHapticEngine? = {
    guard CHHapticEngine.capabilitiesForHardware().supportsHaptics else { return nil }
    let engine = try? CHHapticEngine()
    engine?.isAutoShutdownEnabled = true
    engine?.playsHapticsOnly = true
    return engine
  }()

  /// Une goutte tombe dans l'eau : un choc net, un creux, puis une onde qui s'éteint.
  static func drop() {
    guard let engine else { return notice.notificationOccurred(.success) }
    func event(_ type: CHHapticEvent.EventType, _ at: Double, _ strength: Float, _ sharp: Float, _ length: Double = 0) -> CHHapticEvent {
      CHHapticEvent(eventType: type, parameters: [
        CHHapticEventParameter(parameterID: .hapticIntensity, value: strength),
        CHHapticEventParameter(parameterID: .hapticSharpness, value: sharp),
      ], relativeTime: at, duration: length)
    }
    let events = [event(.hapticTransient, 0, 1, 0.75), event(.hapticContinuous, 0.07, 0.42, 0.08, 0.26), event(.hapticTransient, 0.13, 0.5, 0.3), event(.hapticTransient, 0.23, 0.24, 0.15)]
    let fade = CHHapticParameterCurve(parameterID: .hapticIntensityControl, controlPoints: [
      .init(relativeTime: 0.07, value: 1), .init(relativeTime: 0.33, value: 0),
    ], relativeTime: 0)
    do {
      try engine.start()
      try engine.makePlayer(with: CHHapticPattern(events: events, parameterCurves: [fade])).start(atTime: CHHapticTimeImmediate)
    } catch { notice.notificationOccurred(.success) }
  }
}
