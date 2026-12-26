import XCTest

/// Les tickets à côté des pull requests, jusqu'à la session qui s'en charge.
extension RelayUITests {
  func test96Tickets() {
    openDemo()
    app.tabBars.buttons["Relectures"].tap()
    app.buttons["Tickets"].tap()
    let ticket = app.cells.containing(NSPredicate(format: "label CONTAINS 'créneau du samedi'")).firstMatch
    expect(ticket, "les tickets")
    settle()
    shoot("180 tickets")
    ticket.tap()
    let give = app.buttons["Confier à un agent"]
    expect(give, "le ticket s'ouvre", within: 8)
    settle()
    shoot("181 ticket")
    audit("ticket")
    give.tap()
    expect(find("avec la consigne de ne pas la fusionner"), "ce qui va se passer", within: 5)
    settle(1.5)
    shoot("182 confier un ticket")
    app.navigationBars.buttons["Confier"].tap()
    // Comme avec l'agent, la session porte le nom de sa branche.
    let opened = app.navigationBars.matching(NSPredicate(format: "identifier BEGINSWITH 'ticket-21'")).firstMatch
    expect(opened, "la session s'ouvre", within: 8)
  }
}
