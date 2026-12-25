import RelayKit
import SwiftUI

/// Une demande d'un agent. On glisse vers la droite pour autoriser, vers la gauche pour refuser ; les
/// boutons font la même chose. Un cran se sent sous le doigt quand le geste devient décidé.
struct AskCard: View {
  @Environment(AppModel.self) private var model
  @Environment(ServerStore.self) private var store
  @Environment(\.accessibilityReduceMotion) private var still
  @Environment(\.dynamicTypeSize) private var typeSize
  var ask: Ask
  /// Dans la conversation, le nom de la session est déjà en haut de l'écran.
  var showsSession = true
  @State private var shift: CGFloat = 0
  @State private var isPast = false
  @State private var isSending = false
  @State private var reading = false

  static let notch: CGFloat = 112

  var body: some View {
    let content = ask.request.content
    VStack(alignment: .leading, spacing: 14) {
      if showsSession {
        Button { model.show(session: ask.session.id) } label: {
          HStack(spacing: 8) {
            DropMark(mood: .asking, size: 22)
            Text(ask.session.name).font(.subheadline.weight(.semibold)).lineLimit(typeSize.isAccessibilitySize ? 2 : 1).layoutPriority(1)
            if !typeSize.isAccessibilitySize { Text(Format.name(of: ask.session.cwd)).font(.subheadline).foregroundStyle(Ink.soft).lineLimit(1) }
            Spacer(minLength: 0)
            Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(.tertiary)
          }
          .contentShape(.rect)
        }
        .buttonStyle(.plain)
      }
      switch content {
      case .approval(let body): Approval(content: body)
      case .plan(let body): Plan(text: body.plan) { reading = true }
      case .folder(let body): Folder(path: body.path, tool: ask.session.kind.toolName)
      case .questions(let body): QuestionForm(questions: body.questions, isSending: isSending) { answer($0, allows: false) }
      case .unknown: Text("Cette demande vient d’un agent plus récent. Répondez-y dans le terminal, ou mettez Relay à jour.").font(.subheadline)
      }
      if !content.choices.isEmpty { buttons(content) }
    }
    .padding(18)
    .frame(maxWidth: .infinity, alignment: .leading)
    .background(Ink.card, in: .rect(cornerRadius: 28))
    .overlay { if canSwipe { wash } }
    .clipShape(.rect(cornerRadius: 28))
    .compositingGroup()
    .shadow(color: .black.opacity(0.07), radius: 18, y: 8)
    .offset(x: shift)
    .rotationEffect(.degrees(still ? 0 : shift / 34), anchor: .bottom)
    .opacity(isSending ? 0.55 : 1)
    .gesture(HorizontalPan(isEnabled: canSwipe && !isSending, changed: moved, ended: dropped))
    .sheet(isPresented: $reading) { if case .plan(let body) = content { PlanSheet(text: body.plan) } }
    .accessibilityElement(children: .contain)
    .accessibilityActions {
      if let yes = content.choices.approval { Button(yes.effect.label(content.brief.matter)) { choose(yes) } }
      if let no = content.choices.refusal { Button(no.effect.label(content.brief.matter)) { choose(no) } }
    }
  }

  private var canSwipe: Bool { ask.request.content.choices.approval != nil && ask.request.content.choices.refusal != nil }

  /// Ce que ferait le geste s'il s'arrêtait là.
  private var wash: some View {
    let progress = min(1, abs(shift) / Self.notch)
    let yes = shift > 0
    let matter = ask.request.content.brief.matter
    return ZStack(alignment: yes ? .leading : .trailing) {
      (yes ? Ink.ok : Ink.danger).opacity(0.9 * (isPast ? 1 : progress * 0.55))
      Label((yes ? ChoiceEffect.allowOnce : .deny).short(matter), systemImage: yes ? "checkmark" : "xmark")
        .font(.title3.weight(.bold)).foregroundStyle(Ink.card)
        .scaleEffect(isPast ? 1.08 : 0.9 + 0.1 * progress).opacity(isPast ? 1 : progress)
        .padding(28)
    }
    .animation(.snappy(duration: 0.16), value: isPast)
    .allowsHitTesting(false)
    .accessibilityHidden(true)
  }

  @ViewBuilder private func buttons(_ content: RequestContent) -> some View {
    let matter = content.brief.matter
    let main = [content.choices.approval, content.choices.refusal].compactMap(\.self)
    let others = content.choices.filter { !main.contains($0) }
    // En très grands caractères, les réponses s'empilent plutôt que de se couper.
    let layout = typeSize.isAccessibilitySize ? AnyLayout(VStackLayout(spacing: 10)) : AnyLayout(HStackLayout(spacing: 8))
    GlassEffectContainer(spacing: 8) {
      layout {
        // Le refus prend la largeur de ses mots, l'accord le reste.
        if let no = content.choices.refusal { Button { choose(no) } label: { reply(no, matter, fills: typeSize.isAccessibilitySize) }.buttonStyle(.glass).layoutPriority(1) }
        if let yes = content.choices.approval { Button { choose(yes) } label: { reply(yes, matter) }.prominent() }
        if !others.isEmpty {
          Menu {
            ForEach(others) { choice in
              Button { choose(choice) } label: {
                Text(choice.effect.label(matter))
                if let scope = choice.scope { Text("S’applique à \(scope)") }
              }
            }
          } label: { Image(systemName: "ellipsis").frame(width: 22, height: 22) }
            .buttonStyle(.glass).buttonBorderShape(.circle)
            .accessibilityLabel("Autres réponses")
        }
      }
      .controlSize(.large)
      .font(.body.weight(.semibold))
    }
    .disabled(isSending)
  }

  private func reply(_ choice: ApprovalChoice, _ matter: Matter, fills: Bool = true) -> some View {
    Text(choice.effect.short(matter)).lineLimit(1).minimumScaleFactor(0.8).frame(maxWidth: fills ? .infinity : nil)
  }

  // MARK: Geste

  private func moved(_ new: CGFloat) {
    if shift == 0 { Haptics.ready() }
    // Au-delà du cran, la carte résiste.
    let over = max(0, abs(new) - Self.notch)
    shift = new.sign == .minus ? -(min(abs(new), Self.notch) + over * 0.55) : min(new, Self.notch) + over * 0.55
    let past = abs(new) >= Self.notch
    if past != isPast {
      past ? Haptics.notch() : Haptics.release()
      isPast = past
    }
  }

  private func dropped(_ end: CGFloat, _ speed: CGFloat) {
    let content = ask.request.content
    guard isPast, let choice = end > 0 ? content.choices.approval : content.choices.refusal else { return back() }
    withAnimation(.smooth(duration: 0.28)) { shift = end > 0 ? 520 : -520 }
    choose(choice)
  }

  private func back() {
    withAnimation(.spring(duration: 0.42, bounce: 0.28)) { shift = 0 }
    isPast = false
  }

  private func choose(_ choice: ApprovalChoice) { answer(.choice(.init(id: choice.id)), allows: choice.effect.allows) }

  private func answer(_ reply: ChatReply, allows: Bool) {
    guard !isSending else { return }
    isSending = true
    Task {
      if await Guard.allows(allows) {
        let sent: Void? = await model.attempt { try await store.answer(ask, reply) }
        if sent != nil { Haptics.drop() }
      }
      isSending = false
      // La carte n'a pas disparu : la réponse n'est pas partie, elle revient.
      back()
    }
  }
}

private struct Approval: View {
  @Environment(\.dynamicTypeSize) private var typeSize
  var content: RequestContent.Approval

  var body: some View {
    let tool = content.tool
    VStack(alignment: .leading, spacing: 10) {
      Text(tool.title ?? tool.action.ask).font(.title3.weight(.semibold)).fixedSize(horizontal: false, vertical: true)
      if let subject = tool.subject {
        HStack(alignment: .top, spacing: 10) {
          Image(systemName: tool.action.symbol).foregroundStyle(Ink.soft).font(.footnote).padding(.top, 2).accessibilityHidden(true)
          Text(subject).font(.footnote.monospaced()).textSelection(.enabled).lineLimit(8)
          Spacer(minLength: 0)
          if let file = tool.files.first, tool.files.count == 1, !typeSize.isAccessibilitySize { Lines(added: file.added, removed: file.removed) }
        }
        .padding(12)
        .background(Ink.sunken, in: .rect(cornerRadius: 14))
      }
      if tool.files.count == 1, let file = tool.files.first, !file.patch.isEmpty { DiffView(patch: file.patch, limit: 6) } else {
        ForEach(tool.files, id: \.path) { FileChangeRow(file: $0) }
      }
      if let reason = content.reason { Text(reason).font(.footnote).foregroundStyle(Ink.soft) }
    }
  }
}

private struct Plan: View {
  var text: String
  var read: () -> Void
  @State private var height: CGFloat = 0

  private static let room: CGFloat = 200
  /// Un plan court se lit d'un coup : ni fondu, ni bouton.
  private var isCut: Bool { height > Self.room + 1 }

  var body: some View {
    VStack(alignment: .leading, spacing: 10) {
      Text("Suivre ce plan ?").font(.title3.weight(.semibold))
      MarkdownView(text: text, size: .small).fixedSize(horizontal: false, vertical: true)
        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height = $0 }
        .frame(maxHeight: Self.room, alignment: .top).clipped()
        .mask(LinearGradient(stops: [.init(color: .black, location: isCut ? 0.7 : 1), .init(color: isCut ? .clear : .black, location: 1)], startPoint: .top, endPoint: .bottom))
      if isCut { Button("Lire le plan en entier", action: read).font(.subheadline.weight(.medium)) }
    }
  }
}

private struct PlanSheet: View {
  @Environment(\.dismiss) private var dismiss
  var text: String

  var body: some View {
    NavigationStack {
      ScrollView { MarkdownView(text: text).padding(20).frame(maxWidth: .infinity, alignment: .leading) }
        .background(Ink.page)
        .navigationTitle("Plan proposé").toolbarTitleDisplayMode(.inline)
        .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Fermer", systemImage: "xmark") { dismiss() } } }
    }
    .presentationDetents([.medium, .large])
  }
}

private struct Folder: View {
  var path: String
  var tool: String

  var body: some View {
    VStack(alignment: .leading, spacing: 10) {
      Text("Travailler dans ce dossier ?").font(.title3.weight(.semibold))
      Text(path).font(.footnote.monospaced()).padding(12).frame(maxWidth: .infinity, alignment: .leading).background(Ink.sunken, in: .rect(cornerRadius: 14))
      Text("\(tool) pourra y lire et modifier des fichiers. Un dossier peut aussi contenir des réglages qui lancent du code : n’approuvez que ceux que vous connaissez.")
        .font(.footnote).foregroundStyle(Ink.soft)
    }
  }
}

/// Les questions, une à la fois.
struct QuestionForm: View {
  var questions: [ChatQuestion]
  var isSending: Bool
  var send: (ChatReply) -> Void
  @State private var at = 0
  @State private var chosen: [String: [String]] = [:]
  @State private var written: [String: String] = [:]
  @FocusState private var isWriting: Bool

  var body: some View {
    if questions.indices.contains(at) {
      let question = questions[at]
      VStack(alignment: .leading, spacing: 12) {
        if questions.count > 1 { Text("Question \(at + 1) sur \(questions.count)").font(.footnote).foregroundStyle(Ink.soft).monospacedDigit().contentTransition(.numericText()) }
        Text(question.question).font(.title3.weight(.semibold)).fixedSize(horizontal: false, vertical: true)
        if question.multiple { Text("Plusieurs réponses possibles").font(.footnote).foregroundStyle(Ink.soft) }
        ForEach(question.options, id: \.label) { option(question, $0) }
        if question.freeText || question.options.isEmpty {
          let text = Binding { written[question.id] ?? "" } set: { written[question.id] = $0 }
          Group {
            if question.secret { SecureField("Votre réponse", text: text, prompt: .hint("Votre réponse")) } else { TextField("Votre réponse", text: text, prompt: .hint(question.options.isEmpty ? "Votre réponse" : "Autre réponse"), axis: .vertical).lineLimit(1...5) }
          }
          .focused($isWriting).padding(12).background(Ink.sunken, in: .rect(cornerRadius: 14))
        }
        GlassEffectContainer(spacing: 10) {
          HStack(spacing: 10) {
            if at > 0 { Button("Précédente", systemImage: "chevron.left") { step(-1) }.labelStyle(.iconOnly).buttonStyle(.glass).buttonBorderShape(.circle) } else {
              Button { send(.dismiss) } label: { Text("Ne pas répondre").lineLimit(1).minimumScaleFactor(0.75) }.buttonStyle(.glass).layoutPriority(1)
            }
            Button(action: next) { Text(at + 1 < questions.count ? "Suivante" : "Répondre").lineLimit(1).minimumScaleFactor(0.75).frame(maxWidth: .infinity) }
              .prominent().disabled(answers(question).isEmpty)
          }
          .controlSize(.large).font(.body.weight(.semibold))
        }
        .disabled(isSending)
      }
      .id(question.id)
      .transition(.blurReplace)
    }
  }

  private func option(_ question: ChatQuestion, _ option: QuestionOption) -> some View {
    let isOn = chosen[question.id, default: []].contains(option.label)
    return Button {
      Haptics.tick()
      isWriting = false
      withAnimation(.snappy(duration: 0.2)) { toggle(question, option.label) }
    } label: {
      HStack(spacing: 12) {
        Image(systemName: isOn ? (question.multiple ? "checkmark.square.fill" : "checkmark.circle.fill") : (question.multiple ? "square" : "circle"))
          .font(.title3).foregroundStyle(isOn ? Ink.accent : Ink.soft).contentTransition(.symbolEffect(.replace))
        VStack(alignment: .leading, spacing: 1) {
          Text(option.label).font(.body.weight(.medium))
          if let description = option.description, !description.isEmpty { Text(description).font(.footnote).foregroundStyle(Ink.soft) }
        }
        Spacer(minLength: 0)
      }
      .multilineTextAlignment(.leading)
      .padding(12)
      .background(isOn ? Ink.accent.opacity(0.13) : Ink.sunken, in: .rect(cornerRadius: 16))
      .contentShape(.rect)
    }
    .buttonStyle(.plain)
    .accessibilityAddTraits(isOn ? .isSelected : [])
  }

  private func toggle(_ question: ChatQuestion, _ label: String) {
    var list = chosen[question.id, default: []]
    if let index = list.firstIndex(of: label) { list.remove(at: index) } else if question.multiple { list.append(label) } else {
      list = [label]
      written[question.id] = nil
    }
    chosen[question.id] = list
  }

  private func answers(_ question: ChatQuestion) -> [String] {
    let text = (written[question.id] ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
    // Une réponse écrite remplace un choix unique, et s'ajoute aux choix multiples.
    if text.isEmpty { return chosen[question.id, default: []] }
    return question.multiple ? chosen[question.id, default: []] + [text] : [text]
  }

  private func step(_ by: Int) { withAnimation(.snappy) { at += by } }

  private func next() {
    guard at + 1 == questions.count else {
      Haptics.tick()
      return step(1)
    }
    send(.answers(.init(answers: Dictionary(questions.map { ($0.id, answers($0)) }, uniquingKeysWith: { $1 }))))
  }
}

extension RequestContent {
  var choices: [ApprovalChoice] {
    switch self {
    case .approval(let body): body.choices
    case .plan(let body): body.choices
    case .folder(let body): body.choices
    case .questions, .unknown: []
    }
  }
}

/// La pile des demandes. La suivante se devine derrière celle du dessus.
struct AskDeck: View {
  var asks: [Ask]

  var body: some View {
    TopPinned {
      if let first = asks.first {
        AskCard(ask: first)
          .background(alignment: .bottom) {
            ZStack(alignment: .bottom) {
              ForEach(Array(asks.dropFirst().prefix(2).enumerated().reversed()), id: \.element.id) { depth, ask in
                RoundedRectangle(cornerRadius: 28).fill(Ink.card).opacity(depth == 0 ? 0.8 : 0.5)
                  .overlay(alignment: .bottom) {
                    if depth == 0 { Text(ask.session.name).font(.caption).foregroundStyle(Ink.soft).lineLimit(1).padding(.horizontal, 20).padding(.bottom, 7) }
                  }
                  .padding(.horizontal, CGFloat(depth + 1) * 14)
                  .offset(y: depth == 0 ? 28 : 40)
              }
            }
            .accessibilityHidden(true)
          }
          .id(first.id)
          .transition(.asymmetric(insertion: .scale(scale: 0.96).combined(with: .opacity), removal: .opacity))
      }
    }
    .padding(.bottom, asks.count > 2 ? 40 : asks.count > 1 ? 28 : 0)
    .animation(.spring(duration: 0.4, bounce: 0.2), value: asks.map(\.id))
  }
}

/// Garde le haut en place. Une ligne de liste change de hauteur moins vite que son contenu, qu'elle centre :
/// sans cela, l'en-tête de la demande suivante se couperait le temps du mouvement.
private struct TopPinned: Layout {
  func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
    let sizes = subviews.map { $0.sizeThatFits(ProposedViewSize(width: proposal.width, height: nil)) }
    let ideal = CGSize(width: sizes.map(\.width).max() ?? 0, height: sizes.map(\.height).max() ?? 0)
    guard let room = proposal.height, room.isFinite, room > 0 else { return ideal }
    return CGSize(width: ideal.width, height: min(room, ideal.height))
  }

  func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
    for view in subviews { view.place(at: bounds.origin, anchor: .topLeading, proposal: ProposedViewSize(width: bounds.width, height: nil)) }
  }
}
