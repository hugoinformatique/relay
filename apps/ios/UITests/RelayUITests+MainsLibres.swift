import XCTest

extension RelayUITests {
  /// La démonstration simule le micro ; cet argument simule aussi la voix.
  private func openHandsFree(_ session: String) {
    app.launchArguments += ["-handsFreeSilent", "YES"]
    openDemo()
    // Sa ligne, ou l'en-tête de sa demande : une cellule qui contient seulement son nom peut être la pile des demandes.
    let row = app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", session)).firstMatch
    for _ in 0..<6 where !(row.exists && row.isHittable) { app.swipeUp() }
    expect(row, "la session \(session)")
    row.tap()
    expect(app.navigationBars.staticTexts[session], "la conversation")
    settle(1.5)
  }

  /// Un tour complet : écouter, envoyer, attendre, lire, réécouter, puis se mettre en pause au lieu d'écouter sans fin.
  func test2MainsLibres() {
    openHandsFree("Totaux de facture")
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
    openHandsFree("Entretien d’hiver")
    app.navigationBars.buttons["Plus"].tap()
    app.buttons["Mains libres"].tap()
    expect(find("Question 1 sur 2"), "la question est lue")
    shoot("55 mains libres, question")
    expect(find("Question 2 sur 2"), "la première réponse est prise", within: 30)
    expect(find("Relay : C’est fait"), "les réponses sont parties, la suite est lue", within: 60)
    shoot("56 mains libres, question répondue")
    app.buttons["Terminer"].tap()
  }

  /// Une autorisation est lue, puis attend le doigt aussi longtemps qu'il faut.
  func test2MainsAutorisation() {
    openHandsFree("Réservation du samedi")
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
    expect(find("Relay : C’est fait"), "autorisé au doigt, la suite est lue", within: 40)
    shoot("58 mains libres, après accord")
    app.buttons["Terminer"].tap()
  }
}
