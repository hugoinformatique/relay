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
    expect(app.buttons["Retirer l’image 1"], "la capture rejoint le message")
    settle()
    shoot("84 capture jointe")
    let field = app.textViews.firstMatch.exists ? app.textViews.firstMatch : app.textFields.firstMatch
    XCTAssertEqual(field.value as? String, "Sur la page / : ")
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
    settle()
    shoot("86 choix de l’agent")
  }
}
