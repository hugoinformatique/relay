import XCTest

/// Le résumé du jour, et le rappel qui y ramène.
extension RelayUITests {
  func test96Aujourdhui() {
    openDemo()
    shoot("129 accueil, entrées")
    app.buttons["Aujourd’hui"].firstMatch.tap()
    expect(find("Vérifie les arrondis de la TVA"), "la journée se lit")
    settle()
    shoot("130 aujourd’hui")
    app.swipeUp()
    settle()
    shoot("131 aujourd’hui, suite")
    let next = app.navigationBars.buttons["Jour suivant"]
    XCTAssertFalse(next.isEnabled, "rien après aujourd'hui")
    app.navigationBars.buttons["Jour précédent"].tap()
    expect(find("Rien ce jour-là"), "la veille est calme", within: 5)
    shoot("132 jour sans rien")
    XCTAssertTrue(next.isEnabled, "on peut revenir")
    next.tap()
    expect(find("Vérifie les arrondis de la TVA"), "retour à aujourd'hui", within: 5)
    audit("aujourd’hui")
    app.navigationBars.buttons.element(boundBy: 0).tap()

    app.navigationBars.buttons["Réglages"].tap()
    let reminder = app.switches["Rappel quotidien"]
    for _ in 0..<5 where !(reminder.exists && reminder.isHittable) { app.swipeUp() }
    XCTAssertEqual(reminder.value as? String, "0", "arrêté au départ")
    XCTAssertFalse(app.datePickers.firstMatch.exists, "pas d'heure tant qu'il est arrêté")
    reminder.coordinate(withNormalizedOffset: CGVector(dx: 0.93, dy: 0.5)).tap()
    // L'autorisation n'est demandée qu'ici.
    let allow = home.buttons["Allow"]
    if allow.waitForExistence(timeout: 5) { allow.tap() }
    expect(app.datePickers.firstMatch, "l'heure se choisit", within: 6)
    settle()
    XCTAssertEqual(reminder.value as? String, "1")
    shoot("133 rappel quotidien")
  }
}
