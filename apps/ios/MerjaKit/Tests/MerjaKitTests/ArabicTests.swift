import Foundation
import Testing

@testable import MerjaKit

private func arabic<T>(_ body: () throws -> T) rethrows -> T { try Tongue.$forced.withValue(.ar, operation: body) }

@Suite struct ArabicTests {
  let zone = TimeZone(identifier: "Europe/Paris")!

  private func date(_ day: Int, _ hour: Int = 12, _ minute: Int = 0) -> Date {
    Format.calendar(zone).date(from: DateComponents(year: 2026, month: 12, day: day, hour: hour, minute: minute))!
  }

  /// Les chiffres restent ceux de 0 à 9, et l'année celle du calendrier grégorien, même en Arabie saoudite.
  @Test func datesKeepLatinDigitsAndTheGregorianYear() {
    arabic {
      let now = date(22, 15, 30)
      let eastern = CharacterSet(charactersIn: "٠١٢٣٤٥٦٧٨٩")
      let said = [
        Format.ago(ms: Format.ms(date(4)), now: now, zone: zone), Format.when(ms: Format.ms(date(24, 18, 40)), now: now, zone: zone),
        DayReport.title("2024-12-26", now: now, zone: zone), Planning.day(ms: Format.ms(date(1)), now: now, zone: zone), Format.count(1_200_000),
      ]
      for text in said { #expect(text.rangeOfCharacter(from: eastern) == nil, "\(text)") }
      #expect(said[1].contains("الخميس"))
      #expect(said[2].contains("2024"))
      #expect(Format.calendar(zone).component(.year, from: now) == 2026)
      #expect(Locale(identifier: "ar_SA").identifier != Tongue.ar.locale.identifier)
    }
  }

  @Test func countsTakeTheirFiveForms() {
    arabic {
      #expect([0, 1, 2, 3, 10, 11, 99, 100, 101, 102, 103, 111].map(Tongue.ar.form) == ["other", "one", "two", "few", "few", "many", "many", "other", "other", "other", "few", "many"])
      let forms = [1, 2, 3, 11, 100].map { Format.plural($0, "élément", "éléments") }
      #expect(Set(forms).count == 5, "\(forms)")
      #expect(!forms.joined().contains("%"))
    }
  }

  /// Un nom en lettres latines est isolé dans la phrase ; un nombre ne l'est pas ; l'agent ne reçoit jamais ces marques.
  @Test func namesAreIsolatedExceptForAgents() {
    arabic {
      let list = Format.list(["Camille", "src/app.ts", "Lina"])
      #expect(list == "\u{2068}Camille\u{2069}، \u{2068}src/app.ts\u{2069} و\u{2068}Lina\u{2069}")
      #expect(list.bare == "Camille، src/app.ts وLina")
      #expect(Format.joined(["3000", "Codex"]) == "3000، \u{2068}Codex\u{2069}")
      #expect(!Format.percent(12).contains("\u{2068}"))
      #expect(Saved.added("", list) == list.bare)
    }
    #expect(Format.joined(["Codex", "Principal"]) == "Codex, Principal")
    #expect("Bonjour".readsRightToLeft == false)
    #expect("« مرحبا »".readsRightToLeft == true)
    #expect("12 %".readsRightToLeft == nil)
  }

  @Test func arabicVoiceCommandsAreAsCautiousAsFrench() {
    let question = ChatQuestion(
      freeText: false, id: "q", multiple: true, options: ["صباحًا", "ظهرًا", "مساءً"].map { QuestionOption(label: $0) }, question: "متى؟", secret: false)
    arabic {
      for said in ["توقف.", "توقّف", "قف"] { #expect(Spoken.isStop(said), "\(said)") }
      for said in ["لا تتوقف", "stop the bus", "متى يتوقف"] { #expect(!Spoken.isStop(said), "\(said)") }
      for said in ["المزيد", "أكمل", "اكمل", "اقرأ الباقي"] { #expect(Spoken.isMore(said), "\(said)") }
      #expect(!Spoken.isMore("لا أريد المزيد"))
      for said in ["اثنان", "الثاني", "الخيار الثاني", "رقم ٢", "أختار الثاني من فضلك", "ظهرا"] {
        #expect(Spoken.answer(said, to: question) == ["ظهرًا"], "\(said)")
      }
      #expect(Spoken.answer("الأخير", to: question) == ["مساءً"])
      #expect(Spoken.answer("الأولى", to: question) == ["صباحًا"])
      #expect(Spoken.answer("الأول والثالث", to: question) == ["صباحًا", "مساءً"])
      for said in ["ليس الأول", "لا تأخذ الثاني", "انتظر", "أربعة", "لا"] { #expect(Spoken.answer(said, to: question) == nil, "\(said)") }
      #expect(Spoken.sentences("هل ننشر الآن؟ نعم.") == ["هل ننشر الآن؟", "نعم."])
    }
  }

  /// Les marques qui isolent un nom à l'écran ne partent jamais vers l'agent : il chercherait un chemin qui n'existe pas.
  @Test func nothingInvisibleIsSentToAnAgent() {
    Tongue.$forced.withValue(.ar) {
      let said = Annotation.message(note: "", page: "/tarifs", screen: CGSize(width: 390, height: 844), isDrawn: true)
      #expect(said.contains(" /tarifs"))
      #expect(said == said.bare)
    }
  }

  /// L'app note sa langue pour l'île, les widgets et les notifications, et sait quand ce qu'ils montrent est à refaire.
  @Test func extensionsSpeakTheLanguageOfTheApp() throws {
    let shelf = try #require(UserDefaults(suiteName: "essai-\(UUID().uuidString)"))
    #expect(Tongue.noted(in: shelf) == nil)
    #expect(Tongue.$forced.withValue(.ar) { Tongue.note(in: shelf) })
    #expect(Tongue.noted(in: shelf) == .ar)
    #expect(!Tongue.$forced.withValue(.ar) { Tongue.note(in: shelf) })
    #expect(Tongue.$forced.withValue(.fr) { Tongue.note(in: shelf) })
    #expect(Tongue.noted(in: shelf) == .fr)
    shelf.set("tlh", forKey: "language")
    #expect(Tongue.noted(in: shelf) == nil)
  }

  /// Une table complète, sans rien de français, et la démonstration qui se décode encore.
  @Test func theArabicTableHoldsNoFrench() async throws {
    let (english, table) = (Tongue.en.table, Tongue.ar.table)
    #expect(Set(table.phrases.keys) == Set(english.phrases.keys))
    #expect(Set(table.plurals.keys) == Set(english.plurals.keys))
    for value in Array(table.phrases.values) + table.plurals.values.flatMap(\.values) {
      #expect(value.rangeOfCharacter(from: CharacterSet(charactersIn: "àâäçéèêëîïôöùûüœÀÂÇÉÈÊËÎÏÔÙÛŒ«»?;")) == nil, "\(value)")
    }
    let demo = DemoServer(folder: Fixtures.folder, pace: .zero)
    try await Tongue.$forced.withValue(.ar) {
      for name in Fixtures.names where name.hasPrefix("chat-") { _ = try await demo.load(name, Chat.self) }
      #expect(try await demo.load("prompts", [SavedPrompt].self).first?.name.readsRightToLeft == true)
    }
  }
}
