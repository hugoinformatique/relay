import XCTest

/// La recherche de l'accueil : les sessions tout de suite, puis les mots des conversations.
extension RelayUITests {
  func test96Recherche() {
    openDemo()
    let field = app.searchFields.firstMatch
    for _ in 0..<3 where !(field.exists && field.isHittable) { app.swipeDown() }
    expect(field, "le champ de recherche")
    field.tap()
    field.typeText("tv")
    XCTAssertFalse(find("Dans les conversations").waitForExistence(timeout: 2), "deux lettres ne lisent pas les journaux")
    field.typeText("a")
    expect(find("Dans les conversations"), "le serveur est interrogé", within: 6)
    expect(find("L’agent : "), "l'extrait dit qui parle", within: 6)
    settle()
    shoot("160 recherche")
    field.buttons.firstMatch.tap()
    field.typeText("liens du site")
    let past = app.buttons.matching(NSPredicate(format: "label CONTAINS 'liens du site' AND label CONTAINS 'Claude Code'")).firstMatch
    expect(past, "la conversation passée", within: 8)
    shoot("161 conversation passée")
    past.tap()
    expect(app.buttons["Ajouter"], "elle se rouvre dans une session", within: 8)
    expect(find("Vérifie les liens du site"), "avec ses messages", within: 5)
    settle()
    shoot("162 conversation rouverte")
  }
}
