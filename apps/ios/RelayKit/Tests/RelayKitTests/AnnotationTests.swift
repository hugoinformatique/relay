import Foundation
import Testing
@testable import RelayKit

@Suite struct FramingTests {
  /// Une image de 1200 × 2400 pixels dans un cadre de 400 × 600 points : 4 pixels par point, 50 de marge de chaque côté.
  func framing() -> Framing { Framing(image: CGSize(width: 1200, height: 2400), frame: CGSize(width: 400, height: 600)) }

  @Test func showsTheWholeImageFirst() {
    #expect(framing().rect == CGRect(x: 50, y: 0, width: 300, height: 600))
    #expect(framing().pixel(at: CGPoint(x: 50, y: 0)) == .zero)
    #expect(framing().pixel(at: CGPoint(x: 200, y: 300)) == CGPoint(x: 600, y: 1200))
  }

  @Test func keepsAStrokeInsideTheImage() {
    #expect(framing().pixel(at: CGPoint(x: 10, y: 900)) == CGPoint(x: 0, y: 2400))
  }

  @Test func zoomsWithoutMovingWhatIsUnderTheFingers() {
    var framing = framing()
    let anchor = CGPoint(x: 140, y: 150)
    let before = framing.pixel(at: anchor)
    framing.magnify(by: 3, around: anchor)
    #expect(framing.zoom == 3)
    #expect(abs(framing.pixel(at: anchor).x - before.x) < 0.001)
    #expect(abs(framing.pixel(at: anchor).y - before.y) < 0.001)
    // Un même doigt désigne désormais trois fois moins de pixels.
    #expect(abs(framing.pixel(at: CGPoint(x: anchor.x + 30, y: anchor.y)).x - (before.x + 40)) < 0.001)
  }

  @Test func neverLosesTheImage() {
    var framing = framing()
    framing.move(by: CGSize(width: 500, height: 500))
    #expect(framing.rect.origin == CGPoint(x: 50, y: 0))
    framing.magnify(by: 100, around: .zero)
    #expect(framing.zoom == Framing.closest)
    framing.move(by: CGSize(width: -1e6, height: -1e6))
    #expect(framing.rect.maxX == 400)
    #expect(framing.rect.maxY == 600)
    framing.magnify(by: 0.001, around: .zero)
    #expect(framing.rect == CGRect(x: 50, y: 0, width: 300, height: 600))
  }

  @Test func followsAFrameThatShrinks() {
    var framing = framing()
    framing.fit(in: CGSize(width: 400, height: 300))
    #expect(framing.rect == CGRect(x: 125, y: 0, width: 150, height: 300))
  }
}

@Suite struct AnnotationMessageTests {
  let screen = CGSize(width: 402, height: 874)

  @Test func saysWhatTheAgentLooksAt() {
    let text = Annotation.message(note: " Le bouton est trop bas \n", page: "/tarifs", screen: screen, isDrawn: true)
    #expect(text.hasPrefix("Le bouton est trop bas\n\n"))
    #expect(text.contains("page /tarifs, affichée sur un écran de 402 × 874 points"))
    #expect(text.contains("traits rouges sont de moi"))
  }

  @Test func saysNothingOfAbsentStrokes() {
    let text = Annotation.message(note: "", page: "/", screen: screen, isDrawn: false)
    #expect(text.hasPrefix("Capture de la page /,"))
    #expect(!text.contains("traits"))
  }
}
