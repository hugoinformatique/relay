import XCTest

extension RelayUITests {
  func test3Autres() {
    openDemo()
    app.navigationBars.buttons["Nouvelle session"].tap()
    settle(1.5)
    shoot("10 nouvelle session")
    app.navigationBars.buttons["Fermer"].firstMatch.tap()
    settle()

    app.tabBars.buttons["Projets"].tap()
    settle(1.5)
    shoot("11 projets")
    app.cells.firstMatch.tap()
    settle(1.5)
    shoot("12 projet")
    app.tabBars.buttons["Relectures"].tap()
    settle(1.5)
    shoot("13 relectures")
    app.cells.containing(NSPredicate(format: "label CONTAINS 'Prévenir par SMS'")).firstMatch.tap()
    settle(1.5)
    shoot("14 pull request")
    expect(app.navigationBars.buttons["Donner mon avis"], "la pull request s'ouvre", within: 4)
    app.swipeUp(velocity: .fast)
    app.swipeUp(velocity: .fast)
    settle()
    shoot("15 pull request, fin")
    app.navigationBars.buttons.element(boundBy: 0).tap()
    settle()
    app.cells.containing(NSPredicate(format: "label CONTAINS 'Alléger les photos'")).firstMatch.tap()
    let merge = app.buttons["Fusionner"]
    for _ in 0..<4 where !merge.isHittable { app.swipeUp() }
    expect(merge, "la pull request approuvée se fusionne", within: 4)
    let knob = merge.coordinate(withNormalizedOffset: CGVector(dx: 0, dy: 0.5)).withOffset(CGVector(dx: 30, dy: 0))
    knob.press(forDuration: 0.1, thenDragTo: merge.coordinate(withNormalizedOffset: CGVector(dx: 1, dy: 0.5)), withVelocity: .slow, thenHoldForDuration: 0.1)
    expect(find("Fusionnée dans"), "le glissement fusionne", within: 5)
    settle()
    shoot("34 pull request fusionnée")
    app.tabBars.buttons["Consommation"].tap()
    settle(1.5)
    shoot("16 consommation")
    app.swipeUp()
    settle()
    shoot("17 consommation, graphique")
    // La barre s'est réduite en défilant : remonter la rouvre.
    app.swipeDown(velocity: .fast)
    settle()
    app.tabBars.buttons["Agents"].tap()
    app.navigationBars.buttons["Réglages"].tap()
    settle()
    shoot("18 réglages")
    for (row, name) in [("État du serveur", "24 état du serveur"), ("Outils IA", "25 outils"), ("Dictée", "25 réglage de la dictée"), ("Appareils autorisés", "26 appareils")] {
      app.buttons[row].firstMatch.tap()
      settle(1.2)
      shoot(name)
      app.navigationBars.buttons.element(boundBy: 0).tap()
      settle(0.7)
    }
    app.swipeUp()
    settle()
    shoot("27 réglages, suite")
  }

  /// Répond à tout, d'un geste puis par les boutons, et regarde l'île d'un serveur qui travaille.
  func test5Travail() {
    openDemo()
    app.buttons["Refuser"].firstMatch.tap()
    expect(find("2 réponses sont attendues"), "le refus est parti", within: 5)
    app.buttons["Ne pas répondre"].firstMatch.tap()
    expect(find("Une réponse est attendue"), "la question est passée", within: 5)
    settle()
    shoot("50 dernière demande")
    app.buttons["Suivre"].firstMatch.tap()
    expect(find("au travail"), "plus rien n'attend", within: 5)
    settle(1.5)
    shoot("51 tout est réglé")
    XCUIDevice.shared.press(.home)
    settle(2.5)
    shoot("52 île au travail")
    home.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0)).withOffset(CGVector(dx: 0, dy: 32)).press(forDuration: 1.2)
    settle(1.2)
    shoot("53 île au travail, étendue")
  }

  /// L'audit d'Apple, puis de très grands caractères. Le compte rendu se lit dans le journal.
  func test8Acces() throws {
    openDemo()
    audit("agents")
    // Descendre replie la barre d'onglets ; au retour d'une conversation, elle doit être rouverte.
    app.swipeUp()
    settle()
    XCTAssertFalse(app.tabBars.buttons["Projets"].exists, "descendre replie la barre")
    let cell = app.cells.containing(NSPredicate(format: "label CONTAINS 'Refonte des tarifs'")).firstMatch
    expect(cell, "une session plus bas dans la liste")
    cell.tap()
    settle(1.5)
    audit("conversation")
    app.navigationBars.buttons.element(boundBy: 0).tap()
    settle()
    shoot("69 retour d’une conversation")
    XCTAssertTrue(app.tabBars.buttons["Projets"].waitForExistence(timeout: 3), "la barre d’onglets est rouverte au retour")
    for tab in ["Projets", "Relectures", "Consommation"] {
      app.tabBars.buttons[tab].tap()
      settle(1.2)
      audit(tab)
    }
    app.terminate()
    app.launchArguments += ["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityL"]
    openDemo()
    shoot("70 grands caractères")
    app.swipeUp()
    settle()
    shoot("71 grands caractères, suite")
    app.tabBars.buttons.element(boundBy: 0).tap()
    app.swipeDown(velocity: .fast)
    settle()
    app.tabBars.buttons["Consommation"].tap()
    settle(1.2)
    shoot("72 grands caractères, consommation")
  }
}
