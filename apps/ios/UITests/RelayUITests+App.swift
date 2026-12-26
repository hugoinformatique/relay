import XCTest

extension RelayUITests {
  /// L'app qu'un agent est en train de coder : ouverte depuis sa session, parcourue, puis montrée à l'agent.
  func test2App() {
    openDemo()
    app.cells.containing(NSPredicate(format: "label CONTAINS 'Page d’accueil'")).firstMatch.tap()
    let open = app.navigationBars.buttons["Voir l’app"]
    expect(open, "la session propose son app")
    settle()
    shoot("80 session et son app")
    open.tap()
    expect(app.webViews.staticTexts["Votre vélo, prêt samedi midi"], "la page passe par le tunnel", within: 60)
    settle()
    shoot("81 app en développement")
    app.webViews.buttons["Réserver ce créneau"].tap()
    expect(find("C’est noté pour 10h00"), "la page réagit")
    app.webViews.links["Tarifs"].tap()
    expect(app.webViews.staticTexts["Des prix fixes, pièces à part"], "la deuxième page")
    settle()
    shoot("82 deuxième page")
    app.buttons["Page précédente"].tap()
    expect(app.webViews.staticTexts["Votre vélo, prêt samedi midi"], "le retour")
    // iOS reprend les ports d'une app rangée : la page doit se recharger au retour.
    XCUIDevice.shared.press(.home)
    settle(3)
    app.activate()
    settle()
    app.webViews.links["Tarifs"].tap()
    expect(app.webViews.staticTexts["Des prix fixes, pièces à part"], "la page après un passage à l'arrière-plan")
    app.navigationBars.buttons["Autres apps du projet"].tap()
    settle()
    shoot("83 autres apps")
    app.buttons["entretien-hiver, 4322"].tap()
    expect(app.webViews.staticTexts["Votre vélo, prêt samedi midi"], "l'app de l'autre copie")
    settle()
    app.buttons["Montrer à l’agent"].tap()
    expect(annotation, "la capture s’ouvre pour être annotée")
    settle()
    // Sans dessin ni remarque, elle part comme avant.
    app.buttons["Envoyer"].tap()
    expect(find("Capture de la page /, affichée"), "la capture est partie dans la conversation")
    XCTAssertFalse(find("Les traits rouges").exists, "sans trait, le message n’en parle pas")
    settle()
    shoot("84 capture envoyée")
    app.navigationBars.buttons.element(boundBy: 0).tap()

    app.tabBars.buttons["Projets"].tap()
    app.cells.containing(NSPredicate(format: "label CONTAINS 'atelier-velo'")).firstMatch.tap()
    let row = app.buttons.matching(NSPredicate(format: "label CONTAINS '4321'")).firstMatch
    expect(row, "les apps du projet")
    settle()
    shoot("85 apps du projet")
    row.tap()
    expect(app.webViews.staticTexts["Votre vélo, prêt samedi midi"], "l'app depuis le projet", within: 20)
    app.buttons["Montrer à l’agent"].tap()
    let choice = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Pour '")).firstMatch
    expect(choice, "plusieurs agents : on choisit lequel")
    choice.tap()
    settle()
    shoot("86 choix de l’agent")
  }

  /// La capture se dessine avant de partir : traits, annulation, zoom, remarque dictée, puis l'envoi.
  func test2Annoter() {
    openDemo()
    app.cells.containing(NSPredicate(format: "label CONTAINS 'Page d’accueil'")).firstMatch.tap()
    let open = app.navigationBars.buttons["Voir l’app"]
    expect(open, "la session propose son app")
    open.tap()
    expect(app.webViews.staticTexts["Votre vélo, prêt samedi midi"], "la page passe par le tunnel", within: 60)
    settle()

    let show = app.buttons["Montrer à l’agent"]
    let close = app.navigationBars["Annoter"].buttons["Fermer"]
    show.tap()
    expect(annotation, "la capture à annoter")
    close.tap()
    XCTAssertTrue(annotation.waitForNonExistence(timeout: 5), "sans dessin, elle se ferme sans question")

    show.tap()
    expect(annotation, "la capture à annoter, de nouveau")
    settle()
    XCTAssertEqual(annotation.value as? String, "Aucun trait")
    stroke(from: CGVector(dx: 0.12, dy: 0.62), to: CGVector(dx: 0.88, dy: 0.66))
    stroke(from: CGVector(dx: 0.2, dy: 0.2), to: CGVector(dx: 0.7, dy: 0.3))
    XCTAssertEqual(annotation.value as? String, "2\u{a0}traits")
    app.buttons["Annuler le dernier trait"].tap()
    XCTAssertEqual(annotation.value as? String, "1\u{a0}trait")
    settle()
    shoot("84 annotation")

    // Deux doigts agrandissent sans rien tracer.
    annotation.pinch(withScale: 2.5, velocity: 1.5)
    settle()
    XCTAssertEqual(annotation.value as? String, "1\u{a0}trait, agrandie")
    stroke(from: CGVector(dx: 0.3, dy: 0.45), to: CGVector(dx: 0.7, dy: 0.45))
    XCTAssertEqual(annotation.value as? String, "2\u{a0}traits, agrandie")
    shoot("84 annotation agrandie")
    annotation.pinch(withScale: 0.2, velocity: -2)
    settle()
    XCTAssertEqual(annotation.value as? String, "2\u{a0}traits")
    shoot("84 annotation entière")

    close.tap()
    let leave = app.buttons["Abandonner"]
    expect(leave, "fermer après avoir dessiné se confirme")
    settle()
    shoot("84 abandonner")
    // Toucher à côté : rester.
    app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.7)).tap()
    XCTAssertTrue(leave.waitForNonExistence(timeout: 5), "la question se referme")
    XCTAssertEqual(annotation.value as? String, "2\u{a0}traits", "le dessin est resté")
    app.buttons["Tout effacer"].tap()
    XCTAssertEqual(annotation.value as? String, "Aucun trait")
    stroke(from: CGVector(dx: 0.12, dy: 0.62), to: CGVector(dx: 0.88, dy: 0.66))

    let note = app.textViews["Remarque"].exists ? app.textViews["Remarque"] : app.textFields["Remarque"]
    note.tap()
    note.typeText("Le bouton est trop bas.")
    settle()
    shoot("84 remarque au clavier")
    app.buttons["Dicter la remarque"].tap()
    expect(app.buttons["Terminer la dictée"], "l’enregistrement")
    settle()
    shoot("84 remarque dictée")
    app.buttons["Terminer la dictée"].tap()
    expect(app.buttons["Envoyer"], "le texte dicté, prêt à relire")
    XCTAssertTrue((note.value as? String)?.contains("horaires du samedi") == true, "la dictée complète la remarque")
    settle()
    shoot("84 avant l’envoi")
    app.buttons["Envoyer"].tap()
    expect(find("Les traits rouges sont de moi"), "l’agent reçoit la remarque et ce qu’elle montre")
    XCTAssertTrue(find("Le bouton est trop bas").exists)
    settle()
    shoot("84 annotation envoyée")

    // En très grands caractères, la barre du bas laisse encore voir la page.
    app.terminate()
    app.launchArguments += ["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityL"]
    openDemo()
    app.swipeUp()
    let cell = app.cells.containing(NSPredicate(format: "label CONTAINS 'Refonte des tarifs'")).firstMatch
    for _ in 0..<4 where !(cell.exists && cell.isHittable) { app.swipeUp() }
    cell.tap()
    expect(open, "la session propose son app")
    open.tap()
    expect(app.webViews.staticTexts["Votre vélo, prêt samedi midi"], "la page passe par le tunnel", within: 60)
    show.tap()
    expect(annotation, "la capture à annoter, en grand")
    settle()
    XCTAssertTrue(app.buttons["Envoyer"].isHittable)
    XCTAssertGreaterThan(annotation.frame.height, 250, "la page reste visible")
    audit("annoter")
    shoot("84 annoter en grands caractères")
  }

  private var annotation: XCUIElement { app.descendants(matching: .any)["annotation"] }

  private func stroke(from: CGVector, to: CGVector) {
    annotation.coordinate(withNormalizedOffset: from).press(forDuration: 0.05, thenDragTo: annotation.coordinate(withNormalizedOffset: to), withVelocity: .slow, thenHoldForDuration: 0.05)
  }
}
