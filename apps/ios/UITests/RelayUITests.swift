import XCTest

/// Parcourt l'app dans un simulateur, sur la démonstration puis sur un serveur au certificat épinglé.
/// Chaque étape laisse une capture : les textes se vérifient ici, l'allure se juge à l'œil.
@MainActor final class RelayUITests: XCTestCase {
  let app = XCUIApplication()
  let home = XCUIApplication(bundleIdentifier: "com.apple.springboard")

  override func setUp() async throws {
    continueAfterFailure = false
    app.launchArguments = ["-AppleLanguages", "(fr)", "-AppleLocale", "fr_FR"]
  }

  func shoot(_ name: String) {
    let picture = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
    (picture.name, picture.lifetime) = (name, .keepAlways)
    add(picture)
  }

  func settle(_ seconds: TimeInterval = 0.9) { Thread.sleep(forTimeInterval: seconds) }

  /// Un élément dont le texte contient ces mots, quel que soit son type.
  func find(_ words: String, in root: XCUIElement? = nil) -> XCUIElement {
    (root ?? app).descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS[c] %@", words)).firstMatch
  }

  func expect(_ element: XCUIElement, _ why: String, within seconds: TimeInterval = 12, line: UInt = #line) {
    guard !element.waitForExistence(timeout: seconds) else { return }
    shoot("ECHEC \(why)")
    XCTFail("\(why)\n\(app.debugDescription.prefix(6000))", line: line)
  }

  /// La première ouverture : l'app vient d'être installée.
  static var opened: Date?

  func openDemo() {
    app.launch()
    Self.opened = Self.opened ?? .now
    let demo = app.buttons["Essayer la démonstration"]
    if demo.waitForExistence(timeout: 8) {
      shoot("01 accueil")
      demo.tap()
    }
    expect(app.navigationBars.buttons["Nouvelle session"], "la démonstration s'ouvre")
    settle(1.5)
  }

  func show(_ project: String) {
    app.tabBars.buttons["Projets"].tap()
    // Déjà ouverte : ses sessions portent aussi le nom du projet.
    if app.navigationBars[project].waitForExistence(timeout: 1) { return }
    let row = app.cells.containing(NSPredicate(format: "label CONTAINS %@", project)).firstMatch
    if row.waitForExistence(timeout: 4) { row.tap() }
  }

  /// Ouvre une session depuis la page du projet, avec cette façon de travailler.
  func open(_ place: String, _ fill: () -> Void) {
    show("atelier-velo")
    let new = app.navigationBars.buttons["Nouvelle session ici"]
    expect(new, "la page du projet")
    new.tap()
    let choice = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Façon de travailler'")).firstMatch
    expect(choice, "la façon de travailler")
    // Le clavier s'ouvre avec la feuille et peut cacher ce choix.
    if !choice.isHittable { app.swipeUp() }
    choice.tap()
    app.buttons[place].tap()
    fill()
    app.navigationBars.buttons["Lancer"].tap()
    settle(1.5)
  }

  func audit(_ screen: String) {
    try? app.performAccessibilityAudit { issue in
      print("AUDIT \(screen) : \(issue.compactDescription) | \(issue.element?.label.prefix(80) ?? "sans élément") | \(issue.element?.frame ?? .zero)")
      return true
    }
  }

  /// Photographie chaque format de widget dans la galerie d'iOS.
  func gallery(_ first: Int) throws {
    XCUIDevice.shared.press(.home)
    // Juste après une liaison, un premier appui peut se perdre.
    if !app.wait(for: .runningBackground, timeout: 3) { XCUIDevice.shared.press(.home) }
    settle(1.5)
    home.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.55)).press(forDuration: 2)
    let edit = home.buttons["Edit"]
    guard edit.waitForExistence(timeout: 5) else { shoot("ECHEC édition"); throw XCTSkip("L'écran d'accueil a changé") }
    edit.tap()
    home.buttons["Add Widget"].firstMatch.tap()
    settle(2)
    let search = home.searchFields.firstMatch
    guard search.waitForExistence(timeout: 5) else { shoot("ECHEC galerie"); throw XCTSkip("La galerie a changé") }
    search.tap()
    search.typeText("Relay")
    settle(2)
    home.descendants(matching: .any).matching(NSPredicate(format: "label == 'Relay' AND (elementType == 9 OR elementType == 75 OR elementType == 48)")).allElementsBoundByIndex.last?
      .coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap()
    settle(2)
    for page in first..<first + 4 {
      shoot("\(page) widget")
      home.swipeLeft()
      settle(1.2)
    }
  }
}
