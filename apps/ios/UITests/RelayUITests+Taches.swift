import XCTest

/// Les tâches programmées : lire, programmer, lancer et supprimer.
extension RelayUITests {
  func test96Taches() {
    openDemo()
    app.buttons["Tâches programmées"].firstMatch.tap()
    expect(find("Vérifier les liens du site"), "les tâches de la démonstration")
    settle()
    shoot("140 tâches programmées")
    XCTAssertTrue(find("du lundi au vendredi à 8:30").exists, "le rythme en toutes lettres")

    app.navigationBars.buttons["Programmer une tâche"].tap()
    let name = app.descendants(matching: .any).matching(NSPredicate(format: "label == 'Nom' AND elementType IN {49, 52}")).firstMatch
    expect(name, "le formulaire")
    // Sans nom ni demande, rien ne part.
    app.navigationBars.buttons["Programmer"].tap()
    expect(find("Donnez un nom à cette tâche"), "le nom manque", within: 4)
    name.tap()
    name.typeText("Relire le site")
    let request = app.descendants(matching: .any).matching(NSPredicate(format: "label == 'La demande' AND elementType IN {49, 52}")).firstMatch
    request.tap()
    request.typeText("Relis les pages")
    settle()
    shoot("141 programmer une tâche")
    app.swipeUp()
    settle()
    shoot("142 programmer, le rythme")
    audit("programmer une tâche")
    app.navigationBars.buttons["Programmer"].tap()
    let made = app.cells.containing(NSPredicate(format: "label CONTAINS 'Relire le site'")).firstMatch
    expect(made, "la tâche est dans la liste", within: 6)
    made.tap()
    let run = app.buttons["Lancer maintenant"]
    expect(run, "le détail")
    XCTAssertFalse(app.buttons["Ouvrir la session"].exists, "aucun passage, aucune session à ouvrir")
    run.tap()
    expect(app.buttons["Ouvrir la session"], "le passage a sa session", within: 6)
    settle()
    shoot("143 tâche lancée")
    let remove = app.buttons["Supprimer la tâche"]
    for _ in 0..<4 where !remove.isHittable { app.swipeUp() }
    remove.tap()
    app.buttons["Supprimer"].firstMatch.tap()
    expect(find("Vérifier les liens du site"), "retour à la liste", within: 6)
    XCTAssertFalse(find("Relire le site").exists, "la tâche est supprimée")
  }
}
