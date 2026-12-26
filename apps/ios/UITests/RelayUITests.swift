import Network
import XCTest

/// Parcourt l'app dans un simulateur, sur la démonstration puis sur un serveur au certificat épinglé.
/// Chaque étape laisse une capture : les textes se vérifient ici, l'allure se juge à l'œil.
@MainActor final class RelayUITests: XCTestCase {
  private let app = XCUIApplication()
  private let home = XCUIApplication(bundleIdentifier: "com.apple.springboard")

  override func setUp() async throws {
    continueAfterFailure = false
    app.launchArguments = ["-AppleLanguages", "(fr)", "-AppleLocale", "fr_FR"]
  }

  private func shoot(_ name: String) {
    let picture = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
    (picture.name, picture.lifetime) = (name, .keepAlways)
    add(picture)
  }

  private func settle(_ seconds: TimeInterval = 0.9) { Thread.sleep(forTimeInterval: seconds) }

  /// Un élément dont le texte contient ces mots, quel que soit son type.
  private func find(_ words: String, in root: XCUIElement? = nil) -> XCUIElement {
    (root ?? app).descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS[c] %@", words)).firstMatch
  }

  private func expect(_ element: XCUIElement, _ why: String, within seconds: TimeInterval = 12, line: UInt = #line) {
    guard !element.waitForExistence(timeout: seconds) else { return }
    shoot("ECHEC \(why)")
    XCTFail("\(why)\n\(app.debugDescription.prefix(6000))", line: line)
  }

  private func openDemo() {
    app.launch()
    let demo = app.buttons["Essayer la démonstration"]
    if demo.waitForExistence(timeout: 8) {
      shoot("01 accueil")
      demo.tap()
    }
    expect(app.navigationBars.buttons["Nouvelle session"], "la démonstration s'ouvre")
    settle(1.5)
  }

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

  /// La démonstration simule le micro ; cet argument simule aussi la voix.
  private func openHandsFree(_ session: String, in project: String) {
    app.launchArguments += ["-handsFreeSilent", "YES"]
    openDemo()
    // Par son projet : à l'accueil, les demandes en attente recouvrent leurs sessions.
    show(project)
    let cell = app.cells.containing(NSPredicate(format: "label CONTAINS %@", session)).firstMatch
    for _ in 0..<4 where !(cell.exists && cell.isHittable) { app.swipeUp() }
    expect(cell, "la session \(session)")
    cell.tap()
    expect(app.navigationBars.buttons["Plus"], "la conversation")
    settle(1.5)
  }

  /// Un tour complet : écouter, envoyer, attendre, lire, réécouter, puis se mettre en pause au lieu d'écouter sans fin.
  func test2MainsLibres() {
    openHandsFree("Totaux de facture", in: "facturation")
    shoot("50 bouton mains libres")
    app.buttons["Mains libres"].tap()
    expect(find("Relay écoute"), "le micro écoute")
    settle()
    shoot("51 mains libres, écoute")
    expect(find("Claude Code travaille"), "la demande est partie")
    shoot("52 mains libres, attente")
    expect(find("Relay parle"), "la réponse est lue", within: 30)
    XCTAssertTrue(find("Ceci est la démonstration").exists, "le texte lu reste sous les yeux")
    shoot("53 mains libres, lecture")
    app.buttons["Interrompre et parler"].tap()
    expect(find("Relay écoute"), "toucher coupe la lecture", within: 5)
    expect(find("En pause"), "des silences mettent en pause", within: 30)
    shoot("54 mains libres, pause")
    app.buttons["Reprendre"].tap()
    expect(find("Relay écoute"), "la reprise", within: 5)
    app.buttons["Terminer"].tap()
    expect(app.buttons["Mains libres"], "retour à la conversation")
    XCTAssertTrue(find("Vous : Ajoute aussi les horaires du samedi").exists, "le message dit est dans le fil")
  }

  /// Les deux questions se répondent à la voix.
  func test2MainsQuestion() {
    openHandsFree("Entretien d’hiver", in: "atelier-velo")
    app.navigationBars.buttons["Plus"].tap()
    app.buttons["Mains libres"].tap()
    expect(find("Question 1 sur 2"), "la question est lue")
    shoot("55 mains libres, question")
    expect(find("Question 2 sur 2"), "la première réponse est prise", within: 30)
    expect(find("C’est fait"), "les réponses sont parties", within: 40)
    shoot("56 mains libres, question répondue")
    app.buttons["Terminer"].tap()
  }

  /// Une autorisation est lue, puis attend le doigt aussi longtemps qu'il faut.
  func test2MainsAutorisation() {
    openHandsFree("Réservation du samedi", in: "atelier-velo")
    app.navigationBars.buttons["Plus"].tap()
    app.buttons["Mains libres"].tap()
    expect(find("demande à modifier Reservation.astro"), "l'autorisation est lue")
    expect(find("À vous de décider"), "l'écran attend", within: 30)
    let approve = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Autoriser'")).firstMatch
    expect(approve, "la carte de la demande")
    settle()
    shoot("57 mains libres, autorisation")
    // Le temps de plusieurs tours d'écoute : rien ne doit s'autoriser seul.
    settle(8)
    XCTAssertTrue(find("À vous de décider").exists && approve.exists, "la demande attend toujours")
    approve.tap()
    expect(find("C’est fait"), "autorisé au doigt, la suite est lue", within: 30)
    shoot("58 mains libres, après accord")
    app.buttons["Terminer"].tap()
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

  /// Une session dans sa propre copie du projet, puis une équipe : ses agents se rangent sous celle qui la dirige.
  func test2Equipe() {
    openDemo()
    open("Dans une copie") {
      let name = self.app.textFields["Nom de la copie, facultatif"]
      self.expect(name, "le nom de la copie")
      name.tap()
      name.typeText("Tarifs hiver")
      self.settle()
      self.shoot("87 dans une copie")
    }
    expect(app.navigationBars.staticTexts["Tarifs hiver"], "la session porte le nom de sa copie")
    app.navigationBars.buttons["Plus"].tap()
    app.buttons["Terminer la session"].tap()
    expect(app.buttons["Terminer et retirer sa copie"], "sa copie peut partir avec elle")
    settle()
    shoot("88 terminer et retirer")
    app.buttons["Terminer et retirer sa copie"].tap()
    expect(app.navigationBars.buttons["Nouvelle session"], "le retour à l'accueil")
    XCTAssertFalse(find("Tarifs hiver").exists, "la session est terminée")

    open("En équipe") {
      self.settle()
      self.shoot("89 en équipe")
    }
    expect(app.navigationBars.buttons["Plus"], "la session de tête")
    let field = app.textViews.firstMatch.exists ? app.textViews.firstMatch : app.textFields.firstMatch
    field.tap()
    field.typeText("Refais le site")
    app.buttons["Envoyer"].tap()
    expect(find("« Page des tarifs » a rendu la main"), "celle qui dirige est prévenue", within: 40)
    settle(1.5)
    shoot("90 équipe prévenue")

    app.navigationBars.buttons.element(boundBy: 0).tap()
    settle()
    shoot("91 équipe à l’accueil")
    show("atelier-velo")
    expect(find("équipe de Claude Code"), "l'équipe dans le projet")
    settle()
    shoot("92 équipe dans le projet")
    // Une session y travaille encore : l'agent refuse, et l'écran dit pourquoi.
    let copy = app.staticTexts.matching(NSPredicate(format: "label CONTAINS '/home/demo/copies/'")).firstMatch
    for _ in 0..<8 where !(copy.exists && copy.isHittable) { app.swipeUp() }
    copy.press(forDuration: 1)
    app.buttons["Retirer"].tap()
    expect(app.buttons["Retirer la copie"], "la confirmation")
    settle()
    shoot("93 retirer une copie")
    app.buttons["Retirer la copie"].tap()
    expect(find("Une session est ouverte dans cette copie"), "le refus expliqué")
    shoot("94 copie gardée")
  }

  private func show(_ project: String) {
    app.tabBars.buttons["Projets"].tap()
    // Déjà ouverte : ses sessions portent aussi le nom du projet.
    if app.navigationBars[project].waitForExistence(timeout: 1) { return }
    let row = app.cells.containing(NSPredicate(format: "label CONTAINS %@", project)).firstMatch
    if row.waitForExistence(timeout: 4) { row.tap() }
  }

  /// Ouvre une session depuis la page du projet, avec cette façon de travailler.
  private func open(_ place: String, _ fill: () -> Void) {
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

  func test4Ile() {
    openDemo()
    settle(2)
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

  /// Le serveur se présente de lui-même sur l'écran d'accueil. Écarté, il reste proposé sans se rouvrir.
  func test90Decouverte() throws {
    guard let text = ProcessInfo.processInfo.environment["RELAY_LINK"], let host = URLComponents(string: text)?.queryItems?.first(where: { $0.name == "host" })?.value else { throw XCTSkip("Pas de faux agent") }
    app.launch()
    if app.navigationBars.buttons["Réglages"].waitForExistence(timeout: 6) {
      app.navigationBars.buttons["Réglages"].tap()
      expect(app.buttons["Quitter la démonstration"], "la démonstration se quitte")
      app.buttons["Quitter la démonstration"].tap()
    }
    expect(find("Relay cherche votre serveur"), "l'app cherche")
    settle()
    shoot("28 recherche")
    let bell = NWConnection(host: NWEndpoint.Host(host), port: 7412, using: .tcp)
    bell.start(queue: .main)
    expect(find("Est-ce bien votre serveur"), "le serveur se présente", within: 20)
    settle()
    shoot("29 serveur trouvé")
    app.buttons["Ce n’est pas lui"].tap()
    let row = app.buttons.matching(NSPredicate(format: "label CONTAINS %@", host)).firstMatch
    expect(row, "il reste dans la liste")
    settle(2)
    shoot("29 serveur écarté")
    XCTAssertFalse(app.buttons["Oui, relier"].exists, "il ne se rouvre pas seul")
    row.tap()
    expect(app.buttons["Oui, relier"], "il se relie depuis la liste")
    bell.cancel()
  }

  /// Une version plus récente s'annonce au démarrage, une fois par jour si on la remet à plus tard.
  func test6Version() {
    app.launchEnvironment["RELAY_RELEASE"] = "9.0.0"
    app.launch()
    let news = app.alerts.firstMatch
    expect(news, "la version s'annonce")
    XCTAssertTrue(news.label.contains("9.0.0"))
    settle()
    shoot("35 nouvelle version")
    news.buttons["Plus tard"].tap()
    app.terminate()
    app.launch()
    XCTAssertFalse(news.waitForExistence(timeout: 5), "remise à plus tard")
    app.terminate()
    app.launchEnvironment["RELAY_RELEASE"] = "0.0.1"
    app.launch()
    XCTAssertFalse(news.waitForExistence(timeout: 5), "une version plus ancienne ne s'annonce pas")
  }

  /// La vraie liaison : TLS épinglé, code à usage unique, jeton, flux d'événements. L'app passe par ATS,
  /// ce que les tests du noyau ne font pas. En dernier, car l'app reste ensuite sur ce serveur.
  func test9Liaison() throws {
    guard let text = ProcessInfo.processInfo.environment["RELAY_LINK"], let link = URL(string: text) else { throw XCTSkip("Pas de faux agent") }
    app.launch()
    settle(2)
    app.open(link)
    let join = app.buttons["Relier"]
    expect(join, "le lien ouvre la confirmation", within: 20)
    settle()
    shoot("30 liaison")
    join.tap()
    let allow = home.buttons["Autoriser"]
    if allow.waitForExistence(timeout: 8) { allow.tap() }
    let server = find("Serveur d'essai, relié")
    if !server.waitForExistence(timeout: 15), app.buttons["Détail technique"].exists {
      app.buttons["Détail technique"].tap()
      settle()
    }
    expect(server, "le serveur répond", within: 2)
    settle(2)
    shoot("31 serveur relié")
    // Une app en développement, à travers le vrai certificat et un WebSocket par connexion.
    app.tabBars.buttons["Projets"].tap()
    app.cells.containing(NSPredicate(format: "label CONTAINS 'atelier-velo'")).firstMatch.tap()
    let site = app.buttons.matching(NSPredicate(format: "label CONTAINS '4321'")).firstMatch
    expect(site, "les apps du projet")
    site.tap()
    expect(app.webViews.staticTexts["Votre vélo, prêt samedi midi"], "la page du serveur", within: 20)
    settle()
    shoot("32 app du serveur")
    app.navigationBars.buttons["Fermer"].firstMatch.tap()
    settle()
    // Ici les widgets lisent le serveur eux-mêmes, avec le jeton du Trousseau partagé.
    try? gallery(81)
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

  /// Pose les widgets depuis l'écran d'accueil. Les mots sont ceux du simulateur, en anglais.
  func test7Widgets() throws {
    openDemo()
    // Les widgets montrent ce que l'app a lu en dernier : comptes et limites compris.
    app.tabBars.buttons["Consommation"].tap()
    XCTAssertTrue(app.staticTexts["Atelier"].firstMatch.waitForExistence(timeout: 5))
    settle(2)
    try gallery(61)
  }

  /// L'audit d'Apple, puis de très grands caractères. Le compte rendu se lit dans le journal.
  func test8Acces() throws {
    openDemo()
    audit("agents")
    // Pendant l'audit, la session a pu finir son travail et passer plus bas.
    let cell = app.cells.containing(NSPredicate(format: "label CONTAINS 'Page d’accueil'")).firstMatch
    for _ in 0..<4 where !(cell.exists && cell.isHittable) { app.swipeUp() }
    settle()
    cell.tap()
    settle(1.5)
    audit("conversation")
    app.navigationBars.buttons.element(boundBy: 0).tap()
    settle()
    // Repliée en descendant, la barre d'onglets le reste au retour d'une conversation : la toucher la rouvre.
    if !app.tabBars.buttons["Projets"].exists { app.tabBars.buttons.firstMatch.tap() }
    settle()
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

  /// Photographie chaque format de widget dans la galerie d'iOS.
  private func gallery(_ first: Int) throws {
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

  private func audit(_ screen: String) {
    try? app.performAccessibilityAudit { issue in
      print("AUDIT \(screen) : \(issue.compactDescription) | \(issue.element?.label.prefix(80) ?? "sans élément") | \(issue.element?.frame ?? .zero)")
      return true
    }
  }
}
