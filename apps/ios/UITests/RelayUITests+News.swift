import XCTest

/// Les nouveautés après une mise à jour : une fois, puis à la demande dans les Réglages.
extension RelayUITests {
  func test95Nouveautes() {
    let app = XCUIApplication()
    let language = ["-AppleLanguages", "(fr)", "-AppleLocale", "fr_FR"]
    let keep = { (name: String) in
      let picture = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
      (picture.name, picture.lifetime) = (name, .keepAlways)
      self.add(picture)
    }
    let title = app.staticTexts["Quoi de neuf"]

    // Comme au premier lancement après la mise à jour : la dernière version vue est plus ancienne.
    app.launchArguments = language + ["-newsSeen", "0.3.0"]
    app.launch()
    let demo = app.buttons["Essayer la démonstration"]
    if demo.waitForExistence(timeout: 8) { demo.tap() }
    XCTAssertTrue(title.waitForExistence(timeout: 12), "la feuille s'ouvre\n\(app.debugDescription.prefix(6000))")
    Thread.sleep(forTimeInterval: 1)
    keep("120 nouveautés")
    app.swipeUp()
    Thread.sleep(forTimeInterval: 1)
    keep("121 nouveautés, suite")
    let done = app.buttons["Continuer"]
    XCTAssertTrue(done.isHittable, "le bouton reste en bas")
    done.tap()
    XCTAssertTrue(title.waitForNonExistence(timeout: 8), "la feuille se ferme")

    // Lancée de nouveau, la version est connue : la feuille ne revient pas.
    app.terminate()
    app.launchArguments = language
    app.launch()
    let settings = app.navigationBars.buttons["Réglages"]
    XCTAssertTrue(settings.waitForExistence(timeout: 12), "l'accueil\n\(app.debugDescription.prefix(6000))")
    XCTAssertFalse(title.waitForExistence(timeout: 3), "elle ne s'ouvre qu'une fois")

    settings.tap()
    let entry = app.buttons["Nouveautés"]
    for _ in 0..<5 where !(entry.exists && entry.isHittable) { app.swipeUp() }
    entry.tap()
    XCTAssertTrue(title.waitForExistence(timeout: 8), "relues depuis les Réglages")
    Thread.sleep(forTimeInterval: 1)
    keep("122 nouveautés, depuis les réglages")
  }
}
