import XCTest

/// Les demandes enregistrées : en choisir une remplit la saisie sans envoyer ni effacer.
extension RelayUITests {
  /// La session des factures, où la démonstration garde aussi un état à rétablir.
  func openInvoices() {
    let cell = app.cells.containing(NSPredicate(format: "label CONTAINS 'Totaux de facture'")).firstMatch
    for _ in 0..<5 where !(cell.exists && cell.isHittable) { app.swipeUp() }
    cell.tap()
    expect(app.buttons["Ajouter"], "la conversation s'ouvre")
    settle()
  }

  var message: XCUIElement { app.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH 'Message à' AND elementType IN {49, 52}")).firstMatch }

  func test96Demandes() {
    openDemo()
    openInvoices()
    message.tap()
    message.typeText("Avant tout")
    app.buttons["Ajouter"].tap()
    app.buttons["Demandes enregistrées"].tap()
    expect(find("Expliquer simplement"), "les demandes proposées")
    settle()
    shoot("150 demandes enregistrées")
    XCTAssertFalse(find("Photos de l’atelier").exists, "celle d'un autre projet n'est pas proposée")
    find("Expliquer simplement").tap()
    settle()
    let draft = message.value as? String ?? ""
    XCTAssertTrue(draft.contains("Avant tout"), "le brouillon reste : \(draft)")
    XCTAssertTrue(draft.contains("sans jargon"), "la demande s'ajoute : \(draft)")
    XCTAssertTrue(app.buttons["Envoyer"].exists, "rien n'est parti")
    shoot("151 demande dans la saisie")

    app.buttons["Ajouter"].tap()
    app.buttons["Demandes enregistrées"].tap()
    let save = app.buttons["Enregistrer cette demande"]
    for _ in 0..<4 where !(save.exists && save.isHittable) { app.swipeUp() }
    save.tap()
    let name = app.descendants(matching: .any).matching(NSPredicate(format: "label == 'Nom' AND elementType IN {49, 52}")).firstMatch
    expect(name, "le formulaire")
    name.tap()
    name.typeText("Ma demande")
    settle()
    shoot("152 enregistrer une demande")
    app.navigationBars.buttons["Enregistrer"].tap()
    expect(find("Ma demande"), "elle rejoint la liste", within: 6)
    app.navigationBars.buttons["Fermer"].firstMatch.tap()
    settle()
    app.navigationBars.buttons.element(boundBy: 0).tap()
    app.swipeDown(velocity: .fast)
    app.navigationBars.buttons["Réglages"].tap()
    app.buttons["Demandes enregistrées"].firstMatch.tap()
    expect(find("Ma demande"), "rangée dans les Réglages", within: 6)
    settle()
    shoot("153 rangement des demandes")
  }
}
