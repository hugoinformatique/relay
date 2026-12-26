const list = new Intl.ListFormat("fr-FR", { type: "conjunction" });
/** Au-delà, le brouillon nomme le nombre plutôt que chaque fichier. */
const NAMED = 8;

/** Textes du retour en arrière. */
export const points = {
  title: "Retour en arrière",
  intro:
    "Relay garde l’état des fichiers avant chaque demande. Revenir en arrière change vos fichiers, pas la conversation.",
  loading: "Lecture des états gardés",
  offline: "Relay relira les états gardés dès le retour du serveur.",
  empty: "Aucun état gardé pour l’instant. Relay en garde un à chaque demande envoyée.",
  before: "Revenir avant cette demande",
  beforeRestore: "Avant un retour en arrière",
  unnamed: "Demande au texte indisponible",
  access: {
    no_repository: {
      title: "Ce dossier n’a pas de dépôt Git",
      body: "Le retour en arrière demande un dépôt Git avec au moins un commit.",
    },
    too_large: {
      title: "Ce dépôt est trop gros",
      body: "Il contient trop de fichiers non suivis pour en garder l’état à chaque demande. Ajoutez au fichier « .gitignore » ce qui n’a pas à être suivi.",
    },
    unsupported: {
      title: "Cette session ne garde pas d’état",
      body: "Seules les sessions Claude Code et Codex le font.",
    },
  },

  detailTitle: "Revenir avant cette demande",
  undoTitle: "Annuler un retour",
  reading: "Comparaison des fichiers",
  changes: (count: number) => (count === 1 ? "1 fichier changera" : `${count} fichiers changeront`),
  signs: "Les lignes marquées + reviennent dans vos fichiers, les lignes marquées − en sortent.",
  same: "Vos fichiers sont déjà dans cet état.",
  noPreview: "Aperçu indisponible",
  cut: (shown: number, total: number) => `${shown} fichiers affichés sur ${total}.`,
  kept: "Trop lourds pour avoir été gardés, ces fichiers restent tels quels",
  commits: (count: number) =>
    count === 1
      ? "1 commit fait depuis reste dans l’historique."
      : `${count} commits faits depuis restent dans l’historique.`,
  commitsUnknown: "Nombre de commits faits depuis : indisponible.",
  shared: (names: string[]) =>
    names.length === 1
      ? `${list.format(names)} travaille dans le même dossier : ce qu’elle y a changé depuis sera aussi défait.`
      : `${list.format(names)} travaillent dans le même dossier : ce qu’elles y ont changé depuis sera aussi défait.`,
  otherSession: "Une autre session",
  quoted: (words: string) => `«\u00a0${words}\u00a0»`,
  conversation: "La conversation, elle, ne recule pas : l’agent se souvient de ce qu’il a fait.",
  back: "Voir tous les états",
  confirm: "Revenir à cet état",

  done: (count: number) =>
    count === 1
      ? "1 fichier est revenu à l’état d’avant."
      : `${count} fichiers sont revenus à l’état d’avant.`,
  drafted:
    "Un message pour prévenir l’agent attend dans la saisie de la conversation. Il ne part que si vous l’envoyez.",
  undo: "Annuler ce retour",
  undone: (count: number) =>
    count === 1
      ? "Le retour est annulé, 1 fichier a repris son état."
      : `Le retour est annulé, ${count} fichiers ont repris leur état.`,
  draft: (files: string[], total: number) =>
    total <= NAMED && files.length === total
      ? `Les fichiers sont revenus à l’état d’avant : ${files.join(", ")}. Relis-les avant de continuer.`
      : `Les fichiers sont revenus à l’état d’avant : ${total} fichiers ont changé. Relis ceux dont tu te sers avant de continuer.`,

  busy: {
    title: "Une session travaille dans ce dossier",
    body: "Attendez qu’elle ait fini, ou répondez à sa question, puis réessayez.",
  },
  noRepositoryTitle: "Ce dossier n’a plus de dépôt Git",
};

export const pointFailures = {
  restore_blocked: {
    what: "Le retour est bloqué",
    fix: "Un fichier que Relay ne garde pas occupe la place d’un fichier à rétablir. Déplacez-le, puis réessayez.",
  },
  restore_failed: {
    what: "Le retour n’a pas pu se faire",
    fix: "Le détail technique dit dans quel état sont vos fichiers. Vérifiez-les avant de continuer.",
  },
  point_not_found: {
    what: "Cet état n’est plus gardé",
    fix: "Revenez à la liste et choisissez-en un autre.",
  },
  points_unsupported: {
    what: "Cette session ne garde pas d’état",
    fix: "Seules les sessions Claude Code et Codex le font.",
  },
  points_too_large: {
    what: "Ce dépôt est trop gros",
    fix: "Ajoutez au fichier « .gitignore » ce qui n’a pas à être suivi, puis réessayez.",
  },
};
