const list = new Intl.ListFormat("fr-FR", { type: "conjunction" });

/** Textes des tickets GitHub. */
export const issues = {
  tab: "Tickets",
  tabs: "Ce que montre cette page",
  loading: "Lecture de GitHub",
  offline: "Relay relira GitHub dès le retour du serveur.",
  all: "Tous les tickets",
  verdict: {
    mine: (count: number) =>
      count === 1 ? "Un ticket vous est confié" : `${count} tickets vous sont confiés`,
    open: (count: number) => (count === 1 ? "1 ticket ouvert" : `${count} tickets ouverts`),
    none: "Aucun ticket ouvert",
    body: "Un ticket décrit un problème ou une demande. Vous pouvez le confier à un agent.",
  },
  groups: { mine: "Confiés à vous", others: "Les autres" },
  noneTitle: "Aucun projet n’est relié à GitHub",
  noneBody:
    "Les tickets apparaissent ici pour les projets dont le dépôt distant est sur github.com.",
  by: (number: number, author: string, when: string | undefined, where: string | undefined) =>
    [`#${number} par ${author}`, when, where].filter(Boolean).join(", "),
  taken: "Une session s’en occupe",
  proposed: (number: number) => `Pull request #${number} ouverte`,
  more: (shown: number, open: number, name: string) =>
    `${name} a ${open} tickets ouverts. Relay montre les ${shown} derniers modifiés.`,
  hidden: (names: string[]) =>
    `GitHub ne montre pas les tickets de ${list.format(names)}. Ils sont fermés sur ce dépôt, ou ce compte n’y a pas accès.`,

  opened: (number: number, project: string, when: string | undefined) =>
    [`Ticket #${number} de ${project}`, when && `ouvert ${when}`].filter(Boolean).join(", "),
  author: (name: string) => `Écrit par ${name}`,
  labels: (names: string[]) => `Libellés : ${list.format(names)}`,
  assignees: (names: string[]) => `Confié à ${list.format(names)}`,
  pull: (number: number) => `Voir la pull request #${number}`,
  closed: "Ce ticket est fermé.",
  github: "Voir sur GitHub",
  description: "Description",
  noDescription: "Aucune description",
  discussion: "Discussion",
  cut: "Les commentaires les plus anciens manquent. Ils se lisent sur GitHub.",
  gone: "un compte supprimé",

  openSession: "Ouvrir la session",
  give: "Confier à un agent",
  dialog: {
    title: "Confier ce ticket à un agent",
    what: "Relay ouvre une session dans une copie du projet, sur sa propre branche. L’agent corrige, vérifie, puis ouvre une pull request, avec la consigne de ne pas la fusionner.",
    strangers: "N’importe qui peut écrire un ticket. Relisez-le avant de le confier.",
    tool: "Outil",
    account: "Compte",
    advised: (name: string) => `${name}, conseillé`,
    note: "Vos consignes, facultatives",
    hint: "Par exemple : commence par écrire un test qui montre le problème",
    none: "Installez et connectez Claude Code ou Codex pour confier un ticket.",
    confirm: "Confier le ticket",
  },
};

export const issueFailures = {
  issue_not_found: {
    what: "GitHub ne montre pas ce ticket",
    fix: "Il a pu être supprimé ou déplacé. Revenez à la liste.",
  },
  issue_in_progress: {
    what: "Une session s’occupe déjà de ce ticket",
    fix: "Ouvrez-la depuis le ticket, ou terminez-la avant d’en lancer une autre.",
  },
};
