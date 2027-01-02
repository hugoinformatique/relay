import MerjaKit
import SwiftUI

/// La mise en forme que les agents emploient. Aucune image distante n'est chargée.
struct MarkdownView: View {
  /// La chasse fixe paraît plus grande que le texte autour : le code prend un cran de moins.
  enum Size {
    case body, small, note
    var font: Font { switch self { case .body: .body; case .small: .subheadline; case .note: .footnote } }
    var code: Font { switch self { case .body: .callout.monospaced(); case .small: .footnote.monospaced(); case .note: .caption.monospaced() } }
  }

  var text: String
  var size = Size.body

  var body: some View { Blocks(blocks: MarkdownBlock.parse(text), code: size.code).font(size.font) }

  static func inline(_ text: String, code: Font) -> AttributedString {
    var styled = (try? AttributedString(markdown: MarkdownBlock.linkingImages(text), options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace))) ?? AttributedString(text)
    for run in styled.runs where run.inlinePresentationIntent?.contains(.code) == true {
      styled[run.range].font = code
      styled[run.range].backgroundColor = Ink.sunken
    }
    // Un lien n'ouvre que le web.
    for run in styled.runs { if let link = run.link, link.scheme != "https", link.scheme != "http" { styled[run.range].link = nil } }
    return styled
  }

  private struct Blocks: View {
    var blocks: [MarkdownBlock]
    var code: Font
    var body: some View {
      VStack(alignment: .leading, spacing: 10) {
        ForEach(Array(blocks.enumerated()), id: \.offset) { BlockView(block: $1, code: code) }
      }
    }
  }

  private struct BlockView: View {
    var block: MarkdownBlock
    var code: Font

    var body: some View {
      switch block {
      case .heading(let level, let text):
        Text(inline(text, code: code)).font(level == 1 ? .title3.weight(.semibold) : .headline).padding(.top, 4).reading(text).accessibilityAddTraits(.isHeader)
      case .paragraph(let text): Text(inline(text, code: code)).textSelection(.enabled).reading(text)
      case .list(let items):
        VStack(alignment: .leading, spacing: 5) {
          ForEach(Array(items.enumerated()), id: \.offset) { _, item in
            HStack(alignment: .firstTextBaseline, spacing: 8) {
              mark(item.mark)
              Text(inline(item.text, code: code)).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
            }
            .padding(.leading, CGFloat(item.depth) * 18)
          }
        }
        .reading(items.first?.text ?? "")
      case .code(let language, let text): CodeBlock(language: language, text: text)
      case .quote(let inner):
        AnyView(Blocks(blocks: inner, code: code)).foregroundStyle(Ink.soft).padding(.leading, 12)
          .overlay(alignment: .leading) { Capsule().fill(.quaternary).frame(width: 3) }
      case .table(let header, let rows): TableBlock(header: header, rows: rows)
      case .rule: Divider()
      }
    }

    @ViewBuilder private func mark(_ mark: MarkdownItem.Mark) -> some View {
      switch mark {
      case .bullet: Circle().fill(.secondary).frame(width: 4.5, height: 4.5).alignmentGuide(.firstTextBaseline) { $0[.bottom] + 4 }.accessibilityHidden(true)
      case .number(let number): Text(verbatim: "\(number).").monospacedDigit().foregroundStyle(Ink.soft)
      case .task(let done): Image(systemName: done ? "checkmark.circle.fill" : "circle").foregroundStyle(done ? Ink.ok : Ink.soft).accessibilityLabel(done ? tr("Fait") : tr("À faire"))
      }
    }
  }
}

private struct CodeBlock: View {
  var language: String?
  var text: String

  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      HStack {
        Text(language ?? tr("texte")).font(.caption).foregroundStyle(Ink.soft)
        Spacer()
        CopyButton(text: text, label: tr("Copier le code")).font(.caption).foregroundStyle(Ink.soft).frame(minWidth: 44, minHeight: 32)
      }
      .padding(.leading, 12)
      ScrollView(.horizontal, showsIndicators: false) {
        Text(text).font(.footnote.monospaced()).latin().textSelection(.enabled).padding(.horizontal, 12).padding(.bottom, 12)
      }
    }
    .background(Ink.sunken, in: .rect(cornerRadius: 14))
  }
}

private struct TableBlock: View {
  var header: [String]
  var rows: [[String]]

  var body: some View {
    ScrollView(.horizontal, showsIndicators: false) {
      Grid(alignment: .leading, horizontalSpacing: 18, verticalSpacing: 8) {
        GridRow { ForEach(Array(header.enumerated()), id: \.offset) { Text(MarkdownView.inline($1, code: .caption.monospaced())).font(.footnote.weight(.semibold)) } }
        Divider()
        ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
          GridRow { ForEach(Array(row.enumerated()), id: \.offset) { Text(MarkdownView.inline($1, code: .caption.monospaced())).font(.footnote).frame(maxWidth: 240, alignment: .leading) } }
        }
      }
      .padding(12)
    }
    .background(Ink.sunken, in: .rect(cornerRadius: 14))
  }
}
