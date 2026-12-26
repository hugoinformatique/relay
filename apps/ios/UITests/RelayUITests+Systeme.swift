import XCTest

extension RelayUITests {
  func test4Ile() {
    openDemo()
    // iOS recense les boutons d'une app après l'avoir installée. Avant, il refuse l'appui sans prévenir l'app :
    // « There is no metadata for AnswerIntent » dans ses journaux, vu sept secondes après l'installation.
    settle(max(2, 30 - Date().timeIntervalSince(Self.opened ?? .now)))
    XCUIDevice.shared.press(.home)
    settle(2.5)
    shoot("20 île compacte")
    let island = home.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0)).withOffset(CGVector(dx: 0, dy: 32))
    island.press(forDuration: 1.2)
    settle(1.2)
    shoot("21 île étendue")
    let approve = home.buttons["Autoriser"].firstMatch
    XCTAssertTrue(approve.waitForExistence(timeout: 3), "l'île propose d'autoriser")
    approve.tap()
    settle(2.5)
    shoot("22 île après réponse")
    XCTAssertNotEqual(app.state, .runningForeground, "la réponse part de l'île, sans ouvrir l'app")
    XCUIDevice.shared.press(.home)
    settle()
    // Le centre de notifications montre l'activité telle que l'écran verrouillé.
    let top = home.coordinate(withNormalizedOffset: CGVector(dx: 0.12, dy: 0.002))
    top.press(forDuration: 0.1, thenDragTo: home.coordinate(withNormalizedOffset: CGVector(dx: 0.12, dy: 0.8)))
    settle(2)
    shoot("23 écran verrouillé")
    XCUIDevice.shared.press(.home)
    // Rouverte pendant que le centre de notifications se ferme, l'app s'affiche, mais XCTest la croit
    // encore en arrière-plan et l'essai s'arrête.
    settle(2)
    app.activate()
    // Sur un simulateur neuf, iOS peut mettre plus de vingt secondes à transmettre la première réponse.
    expect(find("2 réponses sont attendues"), "la réponse de l'île est arrivée", within: 40)
  }

  /// Avec Face ID avant d'autoriser, l'île ne garde que le refus et le chemin vers l'app.
  func test4Protection() {
    openDemo()
    protect()
    defer {
      app.activate()
      protect()
    }
    XCUIDevice.shared.press(.home)
    settle(2.5)
    home.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0)).withOffset(CGVector(dx: 0, dy: 32)).press(forDuration: 1.2)
    settle(1.2)
    shoot("28 île protégée")
    XCTAssertTrue(find("Lire et répondre", in: home).waitForExistence(timeout: 3), "l'île mène à l'app")
    XCTAssertTrue(home.buttons["Refuser"].firstMatch.exists, "le refus reste possible")
    XCTAssertFalse(home.buttons["Autoriser"].firstMatch.exists, "rien ne s'autorise hors de l'app")
    XCUIDevice.shared.press(.home)
  }

  /// Bascule « Face ID avant d'autoriser », puis revient aux agents.
  private func protect() {
    app.navigationBars.buttons["Réglages"].tap()
    settle()
    let toggle = app.switches["Face ID avant d’autoriser"].firstMatch
    if !toggle.isHittable { app.swipeUp() }
    settle(0.6)
    let was = toggle.value as? String
    toggle.switches.firstMatch.exists ? toggle.switches.firstMatch.tap() : toggle.tap()
    settle(0.6)
    if toggle.value as? String == was { toggle.coordinate(withNormalizedOffset: CGVector(dx: 0.92, dy: 0.5)).tap() }
    settle()
    XCTAssertNotEqual(toggle.value as? String, was, "le réglage bascule")
    app.navigationBars.buttons["Fermer"].firstMatch.tap()
    settle()
  }

  /// Pose les widgets depuis l'écran d'accueil. Les mots sont ceux du simulateur, en anglais.
  func test7Widgets() throws {
    openDemo()
    // Les widgets montrent ce que l'app a lu en dernier : comptes et limites compris.
    app.tabBars.buttons["Consommation"].tap()
    XCTAssertTrue(app.staticTexts["Atelier"].firstMatch.waitForExistence(timeout: 5))
    settle(2)
    try gallery(61)
  }
}
