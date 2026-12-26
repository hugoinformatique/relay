import Network
import XCTest

extension RelayUITests {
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
}
