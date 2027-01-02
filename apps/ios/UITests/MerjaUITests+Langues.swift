import XCTest

/// La même app sur un iPhone en anglais, puis en arabe : rien n'y reste en français, démonstration comprise.
extension MerjaUITests {
  func test101Anglais() throws {
    try visit(
      "anglais", ["-AppleLanguages", "(en)", "-AppleLocale", "en_GB"],
      Words(demo: "Try the demo", new: "New session", close: "Close", agents: "Agents", projects: "Projects", reviews: "Reviews", usage: "Usage", settings: "Settings", session: "Home page"))
  }

  func test102Arabe() throws {
    try visit(
      "arabe", ["-AppleLanguages", "(ar)", "-AppleLocale", "ar_EG"],
      Words(demo: "العرض التجريبي", new: "جلسة جديدة", close: "إغلاق", agents: "الوكلاء", projects: "المشاريع", reviews: "المراجعات", usage: "الاستخدام", settings: "الإعدادات", session: "الصفحة الرئيسية"))
    // La lecture commence à droite : le premier onglet y est.
    let tabs = app.tabBars.buttons
    XCTAssertGreaterThan(tabs["الوكلاء"].frame.midX, tabs["الاستخدام"].frame.midX)
  }

  private struct Words { var demo, new, close, agents, projects, reviews, usage, settings, session: String }

  private func visit(_ language: String, _ arguments: [String], _ words: Words) throws {
    app.launchArguments = arguments
    let french = /[éèêàâçùûôîœ«»]|\b(le|les|une|des|est|sont|pas|pour|avec|dans|votre|vos|cette|qui|aucune?|sans)\b/.ignoresCase()
    // L'arabe de Merja écrit 0 à 9, comme les terminaux et les commits autour.
    let digits = /[٠-٩]/
    var left: [String] = []
    /// Tout se relève avant de conclure : un seul passage sur un Mac de GitHub dit tout ce qui manque.
    func read(_ screen: String) throws {
      settle(1.5)
      shoot("\(language) \(screen)")
      func walk(_ element: any XCUIElementSnapshot) {
        // Le clavier est celui du système.
        guard element.elementType != .keyboard else { return }
        for text in [element.label, element.value as? String ?? "", element.placeholderValue ?? ""] where text.contains(french) || text.contains(digits) {
          left.append("\(screen) : \(text.prefix(120))")
        }
        element.children.forEach(walk)
      }
      walk(try app.snapshot())
    }

    app.launch()
    let demo = app.buttons[words.demo]
    // Une app déjà ouverte par un autre parcours garde sa démonstration.
    if demo.waitForExistence(timeout: 8 * Self.patience) {
      try read("accueil")
      demo.tap()
    }
    expect(app.navigationBars.buttons[words.new], "la démonstration s'ouvre en \(language)")
    try read("agents")
    app.navigationBars.buttons[words.new].tap()
    try read("nouvelle session")
    app.navigationBars.buttons[words.close].firstMatch.tap()
    settle()
    // Une rangée sous le bord de l'écran n'existe pas encore.
    let session = app.cells.containing(NSPredicate(format: "label CONTAINS %@", words.session)).firstMatch
    if !session.waitForExistence(timeout: 2) || !session.isHittable { app.swipeUp(); settle() }
    session.tap()
    try read("conversation")
    app.navigationBars.buttons.element(boundBy: 0).tap()
    settle()
    for (tab, screen) in [(words.projects, "projets"), (words.reviews, "relectures"), (words.usage, "consommation")] {
      app.tabBars.buttons[tab].tap()
      try read(screen)
      guard tab != words.usage else { continue }
      // Aux relectures, la première rangée choisit entre pull requests et tickets, la suivante est un titre.
      let rows = app.cells
      (tab == words.reviews ? rows.containing(NSPredicate(format: "label CONTAINS %@", "14")).firstMatch : rows.element(boundBy: 0)).tap()
      try read("\(screen), détail")
      app.swipeUp()
      try read("\(screen), suite")
      app.navigationBars.buttons.element(boundBy: 0).tap()
      settle()
    }
    app.tabBars.buttons[words.agents].tap()
    settle()
    app.navigationBars.buttons[words.settings].tap()
    for page in 1...5 {
      try read("réglages \(page)")
      app.swipeUp()
    }
    XCTAssertEqual(Array(Set(left)).sorted(), [], "du français, ou des chiffres d'un autre système, restent à l'écran")
    app.navigationBars.buttons[words.close].firstMatch.tap()
  }
}
