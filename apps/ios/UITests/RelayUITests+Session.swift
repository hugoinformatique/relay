import XCTest

extension RelayUITests {
  func test1Agents() {
    openDemo()
    shoot("02 agents")
    app.swipeUp()
    settle()
    shoot("03 agents, suite")
    app.swipeDown()
    settle()

    let approve = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Autoriser'")).firstMatch
    expect(approve, "une demande attend")
    // Le geste : presque au cran, puis au-delà.
    let from = approve.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0)).withOffset(CGVector(dx: -40, dy: -70))
    from.press(forDuration: 0.05, thenDragTo: from.withOffset(CGVector(dx: 210, dy: 0)), withVelocity: .slow, thenHoldForDuration: 0.1)
    shoot("04 après le geste")
    expect(find("2 réponses sont attendues"), "le geste a autorisé", within: 5)
    settle(1.2)
    shoot("05 question")
    let option = app.buttons.matching(NSPredicate(format: "label CONTAINS '9h'")).firstMatch
    expect(option, "la question propose ses options", within: 5)
    option.tap()
    settle()
    shoot("06 option choisie")
    app.buttons["Suivante"].tap()
    settle()
    app.buttons["Précédente"].tap()
    settle()
  }

  /// La demande dans la conversation, son plan en entier, puis les boutons.
  func test6Demandes() {
    openDemo()
    app.swipeUp()
    let cell = app.cells.containing(NSPredicate(format: "label CONTAINS 'Refonte des tarifs'")).firstMatch
    expect(cell, "la session du plan")
    cell.tap()
    settle(2)
    shoot("40 plan proposé")
    let read = app.buttons["Lire le plan en entier"]
    expect(read, "la carte du plan")
    XCTAssertTrue(read.isHittable, "la demande est visible à l'ouverture")
    read.tap()
    settle(1.2)
    shoot("41 plan en entier")
    app.navigationBars["Plan proposé"].buttons["Fermer"].tap()
    settle()
    app.navigationBars.buttons["Plus"].tap()
    settle()
    shoot("42 menu de la session")
    app.buttons["Changer de compte"].tap()
    settle(1.5)
    shoot("43 changer de compte")
  }

  func test2Relire() {
    openDemo()
    let cell = app.cells.containing(NSPredicate(format: "label CONTAINS 'Page d’accueil'")).firstMatch
    expect(cell, "une session au travail")
    cell.tap()
    let review = {
      self.app.navigationBars.buttons["Plus"].tap()
      self.app.buttons["Relire et enregistrer"].tap()
      self.expect(self.app.navigationBars.staticTexts["Relire"], "l'écran de relecture")
    }
    review()
    expect(find("3 fichiers"), "les fichiers à relire")
    settle(1.5)
    shoot("95 relire")
    app.swipeUp()
    settle()
    shoot("96 relire, suite")
    // La correction se prépare dans la conversation, sans partir.
    let ask = app.buttons["Demander une correction"].firstMatch
    for _ in 0..<4 where !(ask.exists && ask.isHittable) { app.swipeDown() }
    ask.tap()
    let field = app.textViews.firstMatch.exists ? app.textViews.firstMatch : app.textFields.firstMatch
    expect(field, "la conversation")
    XCTAssertTrue((field.value as? String)?.hasPrefix("Dans src/") == true, "la demande est prête")
    settle()
    shoot("97 correction à demander")

    review()
    let leave = app.buttons["Enregistrer creneaux.ts"]
    let message = app.textViews["Message du commit"].exists ? app.textViews["Message du commit"] : app.textFields["Message du commit"]
    // Sous la barre d'enregistrement, une case compte encore comme « touchable » : la faire monter au-dessus.
    for _ in 0..<6 where !(leave.exists && leave.frame.maxY < message.frame.minY - 20) { app.swipeUp(velocity: .slow) }
    // Un toucher pendant que la liste glisse encore ne fait que l'arrêter.
    settle()
    leave.tap()
    // Le nombre et son mot sont liés par une espace insécable.
    let save = app.buttons["Enregistrer 2\u{a0}fichiers"]
    expect(save, "un fichier laissé de côté")
    message.tap()
    message.typeText("Ouvrir le samedi matin")
    settle()
    shoot("98 message du commit")
    save.tap()
    expect(find("Enregistré dans le commit"), "le commit")
    settle()
    shoot("99 enregistré")
    XCTAssertTrue(find("1 fichier").exists, "le fichier laissé reste à relire")
  }

  func test2Session() {
    openDemo()
    let cell = app.cells.containing(NSPredicate(format: "label CONTAINS 'Page d’accueil'")).firstMatch
    expect(cell, "une session au travail")
    cell.tap()
    let field = app.textViews.firstMatch.exists ? app.textViews.firstMatch : app.textFields.firstMatch
    settle(2)
    shoot("07 conversation")
    let steps = app.buttons.matching(NSPredicate(format: "label CONTAINS 'étape' OR label BEGINSWITH 'Modifie' OR label BEGINSWITH 'Lit '")).firstMatch
    if steps.waitForExistence(timeout: 3), steps.isHittable {
      steps.tap()
      settle()
      shoot("08 étapes dépliées")
      steps.tap()
      settle()
    }
    if field.waitForExistence(timeout: 3), field.isEnabled {
      // L'outil travaille : la demande peut attendre son tour.
      for text in ["Relis la page des tarifs", "Corrige la page contact"] {
        field.tap()
        field.typeText(text)
        expect(app.buttons["Mettre à la suite"], "le bouton de mise à la suite")
        if text.hasPrefix("Relis") { shoot("08 mettre à la suite") }
        app.buttons["Mettre à la suite"].tap()
        expect(app.staticTexts[text], "la demande dans la suite")
        guard text.hasPrefix("Relis") else { continue }
        // En pause aussitôt : sur un simulateur lent, l'outil finirait avant la deuxième demande.
        app.buttons["Mettre en pause"].tap()
        expect(app.staticTexts["Suite en pause"], "la pause")
      }
      settle()
      shoot("08 suite")
      app.buttons["Actions sur la demande 2"].tap()
      settle()
      shoot("08 actions sur une demande")
      app.buttons["Modifier"].tap()
      expect(app.buttons["Envoyer"], "la demande revenue dans le champ")
      XCTAssertEqual(field.value as? String, "Corrige la page contact")
      field.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 24))
      app.buttons["Actions sur la demande 1"].tap()
      app.buttons["Retirer de la suite"].tap()
      settle()
      XCTAssertFalse(app.staticTexts["Suite en pause"].exists, "la suite est vide")

      field.tap()
      settle(1.2)
      field.typeText("Ajoute un test")
      settle()
      shoot("09 saisie")
      app.buttons["Envoyer"].tap()
      settle(1.5)
      shoot("10 message envoyé")
      XCTAssertFalse(app.buttons["Revenir en bas"].exists, "le fil suit la fin")

      app.buttons["Joindre une image"].tap()
      app.buttons["Choisir des photos"].tap()
      let photo = app.scrollViews.images.matching(NSPredicate(format: "label CONTAINS 'Photo'")).firstMatch
      expect(photo, "une photo du simulateur")
      settle(1.5)
      // Le sélecteur est une autre app : iOS le montre aux essais, mais ne laisse toucher que l'écran.
      photo.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap()
      settle()
      shoot("10 choix d’une photo")
      app.coordinate(withNormalizedOffset: CGVector(dx: 0.904, dy: 0.164)).tap()
      expect(app.buttons["Retirer l’image 1"], "la vignette")
      settle(1.5)
      shoot("10 image jointe")
      app.buttons["Envoyer"].tap()
      settle(1.5)
      shoot("10 image envoyée")
      XCTAssertFalse(app.buttons["Retirer l’image 1"].exists, "le message emporte l’image")

      // À la fin de la réponse, le bouton d'arrêt part et le micro se décale : l'essai toucherait à côté.
      XCTAssertTrue(app.buttons["Arrêter"].waitForNonExistence(timeout: 15), "la réponse est finie")
      settle()
      app.buttons["Dicter un message"].tap()
      expect(app.buttons["Terminer la dictée"], "l’enregistrement")
      settle(2)
      shoot("10 dictée")
      app.buttons["Terminer la dictée"].tap()
      expect(app.buttons["Envoyer"], "le texte dicté, prêt à relire")
      settle()
      shoot("10 texte dicté")
    }
    app.navigationBars.buttons["Terminal"].tap()
    settle(2.5)
    shoot("19 terminal")
    XCTAssertFalse(app.buttons["Adapter ici"].exists, "le terminal est à la taille de cet écran")
  }
}
