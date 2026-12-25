import LocalAuthentication
import RelayKit

/// Face ID, quand l'utilisateur l'a demandé.
enum Guard {
  static func confirm(_ why: String) async -> Bool {
    let context = LAContext()
    guard context.canEvaluatePolicy(.deviceOwnerAuthentication, error: nil) else { return true }
    return (try? await context.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: why)) ?? false
  }

  /// Avant une réponse qui laisse agir l'agent.
  static func allows(_ approving: Bool) async -> Bool {
    guard approving, Choice.asksFace else { return true }
    return await confirm("Autoriser l’agent à continuer")
  }
}
