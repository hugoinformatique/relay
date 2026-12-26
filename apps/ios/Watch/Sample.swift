import RelayKit

extension WristState {
  /// Des sessions inventées, pour les captures.
  static let sample = WristState(server: "demo", sessions: [
    WristSession(
      id: "a", name: "Entretien d’hiver", folder: "entretien-hiver", mood: .done,
      excerpt: "La page est prête. Les tarifs d’hiver sont en ligne et les 12 tests passent.",
      reply: "La page est prête. Les tarifs d’hiver sont en ligne et les 12 tests passent.\n\n- révision complète à 69 €\n- réglage des freins à 18 €\n\nVoulez-vous aussi que j’ajoute la prise de rendez-vous en bas de page ?"),
    WristSession(
      id: "b", name: "Réservation du samedi", folder: "atelier-velo", mood: .asking,
      excerpt: "J’ai besoin d’une précision avant de continuer.",
      reply: "J’ai besoin d’une précision avant de continuer.",
      ask: WristAsk(
        request: "q", title: "Quels créneaux proposer le samedi ?", question: "creneaux",
        replies: ["Le matin", "Toute la journée"].enumerated().map {
          QuickReply(id: "\($0.offset)", label: $0.element, allows: true, reply: .answers(.init(answers: ["creneaux": [$0.element]])))
        })),
    WristSession(
      id: "c", name: "Refonte des tarifs", folder: "atelier-velo", mood: .asking,
      excerpt: "Je lance les tests avant de livrer.", reply: "Je lance les tests avant de livrer.",
      ask: WristAsk(
        request: "d", title: "Lancer cette commande ?", subject: "npm test -- --run tarifs",
        replies: [
          QuickReply(id: "allow", label: "Autoriser", allows: true, reply: .choice(.init(id: "allow"))),
          QuickReply(id: "deny", label: "Refuser", allows: false, reply: .choice(.init(id: "deny"))),
        ])),
    WristSession(
      id: "d", name: "Page d’accueil", folder: "atelier-velo", mood: .working,
      excerpt: "Je pars de la page actuelle et je garde ses textes.", reply: "Je pars de la page actuelle et je garde ses textes."),
  ])
}
