import XCTest

/// Le retour en arrière : voir, confirmer, annuler ; le message préparé ne part jamais seul.
extension RelayUITests {
  func test96Retour() {
    openDemo()
    openInvoices()
    let asked = find("Vous : Vérifie les arrondis de la TVA")
    expect(asked, "la demande")
    asked.press(forDuration: 1.2)
    let back = app.buttons["Revenir avant cette demande"]
    expect(back, "l'appui long propose le retour", within: 5)
    shoot("170 appui long")
    back.tap()
    expect(find("2 fichiers changeront"), "on voit d'abord ce qui changera", within: 8)
    XCTAssertTrue(find("ne recule pas").exists, "la conversation ne recule pas")
    settle()
    shoot("171 ce qui changera")
    app.buttons["Revenir à cet état"].tap()
    let confirm = app.buttons["Changer les fichiers"]
    expect(confirm, "une confirmation", within: 5)
    shoot("172 confirmer")
    confirm.tap()
    expect(find("fichiers sont revenus"), "le retour est fait", within: 8)
    settle()
    shoot("173 retour fait")
    app.buttons["Annuler ce retour"].tap()
    expect(find("Le retour est annulé"), "le retour s'annule", within: 8)
    app.navigationBars.buttons["Fermer"].firstMatch.tap()
    settle()
    XCTAssertFalse((message.value as? String ?? "").contains("revenus"), "le brouillon proposé disparaît avec l'annulation")

    app.navigationBars.buttons["Plus"].tap()
    app.buttons["Retour en arrière"].tap()
    let kept = app.cells.containing(NSPredicate(format: "label CONTAINS 'arrondis de la TVA'")).firstMatch
    expect(kept, "les états gardés", within: 8)
    XCTAssertTrue(find("Avant un retour en arrière").exists, "le retour est lui-même un état")
    settle()
    shoot("174 états gardés")
    kept.tap()
    app.buttons["Revenir à cet état"].tap()
    app.buttons["Changer les fichiers"].tap()
    expect(find("fichiers sont revenus"), "le retour est fait", within: 8)
    app.navigationBars.buttons["Fermer"].firstMatch.tap()
    settle()
    XCTAssertTrue((message.value as? String ?? "").contains("total.rs"), "le message proposé attend dans la saisie")
    XCTAssertTrue(app.buttons["Envoyer"].exists, "il n'est pas parti")
    shoot("175 message proposé")
  }
}
