import { plural } from "./plural";

type Action =
  | "command"
  | "read"
  | "edit"
  | "search"
  | "web"
  | "agent"
  | "tasks"
  | "question"
  | "plan"
  | "mcp"
  | "other";

/** Textes de la conversation. L'agent garde ses mots ; ceux-ci l'entourent. */
export const chat = {
  thread: "Conversation",
  agentThread: (name: string) => `Conversation du sous-agent ${name}`,
  earlier: "Afficher la suite plus ancienne",
  loading: "Lecture de la conversation",
  emptyTitle: (tool: string) => `${tool} vous écoute`,
  emptyBody: "Décrivez ce que vous voulez faire. Tapez / pour ses commandes.",
  newMessages: "Revenir en bas",
  you: "Vous",
  images: (count: number) => plural(count, "image jointe", "images jointes"),
  waiting: "Envoyé, sera lu à la prochaine étape",
  working: (tool: string) => `${tool} travaille`,
  answering: "En attente de votre réponse",

  actions: {
    command: "Commande",
    read: "Lecture",
    edit: "Modification",
    search: "Recherche",
    web: "Page web",
    agent: "Sous-agent",
    tasks: "Liste de tâches",
    question: "Question",
    plan: "Plan",
    mcp: "Outil MCP",
    other: "Outil",
  } satisfies Record<Action, string>,
  states: {
    running: "en cours",
    done: "terminé",
    failed: "échec",
    denied: "refusé",
    stopped: "interrompu",
  },
  reasoning: "Réflexion",
  steps: (count: number) => plural(count, "étape", "étapes"),
  files: (count: number) => plural(count, "fichier modifié", "fichiers modifiés"),
  failedSteps: (count: number) => plural(count, "échec", "échecs"),
  tasks: (done: number, total: number) => `${done} sur ${total}`,
  taskStates: { pending: "à faire", active: "en cours", done: "faite" },
  truncated: "Suite visible dans le terminal",
  /** Une image d'un texte, montrée comme un lien. GitHub nomme « image » celles qui n'ont pas de nom. */
  image: (name: string) => (/^(image)?$/i.test(name.trim()) ? "Image" : `Image : ${name.trim()}`),
  noAnswer: "Sans réponse",
  lines: (added: number, removed: number) =>
    `${plural(added, "ligne ajoutée", "lignes ajoutées")}, ${plural(removed, "ligne retirée", "lignes retirées")}`,

  notices: {
    command: "Commande",
    output: "Réponse de la commande",
    compacted: "Conversation résumée pour libérer du contexte",
    interrupted: "Arrêté à votre demande",
    error: "L’outil a signalé une erreur",
  },

  weight: {
    title: "Poids de la conversation",
    pill: (tokens: string) => `${tokens} tokens par message`,
    warm: (tokens: string) =>
      `La conversation est longue : chaque message fait relire ${tokens} tokens à l’agent.`,
    cold: (tokens: string) =>
      `Le cache s’est effacé pendant la pause : le prochain message fera relire ${tokens} tokens au plein tarif.`,
    clear: {
      title: "Repartir à neuf",
      body: "Pour un nouveau sujet. L’ancienne conversation se retrouve avec /resume.",
    },
    compact: {
      title: "Résumer et continuer",
      body: "Pour le même sujet. L’agent garde l’essentiel.",
    },
    busy: "Disponible dès que l’agent aura fini.",
  },
  composer: {
    label: (tool: string) => `Message à ${tool}`,
    placeholder: (tool: string) => `Écrire à ${tool}`,
    send: "Envoyer",
    stop: "Arrêter",
    commands: "Commandes",
    noCommand: "Aucune commande de ce nom",
    inTerminal: "dans le terminal",
    blocked: "Répondez d’abord à la question ci-dessus",
    offline: "Hors ligne. Votre message reste ici.",
    attach: "Joindre une image",
    images: "Images à envoyer",
    image: (index: number) => `Image ${index}`,
    removeImage: (index: number) => `Retirer l’image ${index}`,
  },

  queue: {
    title: "À la suite",
    add: "Mettre à la suite",
    next: (tool: string) => `Part quand ${tool} a fini`,
    limit: (at: string | undefined) =>
      at ? `Limite atteinte, reprise ${at}` : "Limite atteinte, reprise au retour du compte",
    holds: {
      paused: "Suite en pause",
      closed: "La suite attend la réouverture",
      question: "La suite attend votre réponse",
      failed: "Dernier envoi incertain : vérifiez la conversation, puis reprenez",
    },
    pause: "Mettre en pause",
    resume: "Reprendre",
    resumed: "Reprendre le travail arrêté",
    edit: "Modifier",
    sendNow: "Envoyer maintenant",
    remove: "Retirer de la suite",
    images: (count: number) => plural(count, "image", "images"),
    reached: "Limite du compte atteinte",
    comeBack: "Reprendre au retour du compte",
    comeBackAt: (at: string) => `Reprendre ${at}`,
  },

  request: {
    position: (at: number, total: number) => `${at} sur ${total}`,
    approve: {
      command: "Lancer cette commande ?",
      read: "Lire ce fichier ?",
      edit: "Appliquer cette modification ?",
      search: "Lancer cette recherche ?",
      web: "Ouvrir cette page ?",
      agent: "Lancer ce sous-agent ?",
      tasks: "Modifier la liste de tâches ?",
      question: "Autoriser cette question ?",
      plan: "Suivre ce plan ?",
      mcp: "Utiliser cet outil MCP ?",
      other: "Utiliser cet outil ?",
    } satisfies Record<Action, string>,
    from: (agent: string) => `Demandé par le sous-agent ${agent}`,
    effects: {
      allow_once: "Autoriser",
      allow_session: "Autoriser pour cette session",
      allow_always: "Toujours autoriser",
      accept_edits: "Autoriser toutes les modifications",
      deny: "Refuser",
    },
    planEffects: {
      allow_once: "Suivre ce plan",
      allow_session: "Suivre ce plan",
      allow_always: "Suivre ce plan",
      accept_edits: "Suivre sans redemander",
      deny: "Continuer à en discuter",
    },
    planTitle: "Plan proposé",
    folderTitle: "Travailler dans ce dossier ?",
    folderBody: (tool: string) =>
      `${tool} pourra y lire et modifier des fichiers. Un dossier peut aussi contenir des réglages qui lancent du code : n’approuvez que ceux que vous connaissez.`,
    folderEffects: {
      allow_once: "Approuver ce dossier",
      allow_session: "Approuver ce dossier",
      allow_always: "Approuver tous les dossiers",
      accept_edits: "Approuver ce dossier",
      deny: "Ne pas ouvrir",
    },
    scope: (scope: string) => `S’applique à ${scope}`,
    instead: "Que faire à la place ? Facultatif",
    several: "Plusieurs réponses possibles",
    other: "Autre réponse",
    otherHint: "Écrire une autre réponse",
    secret: "Réponse masquée",
    next: "Suivante",
    previous: "Précédente",
    submit: "Envoyer la réponse",
    skip: "Ne pas répondre",
    closed: "Une réponse a déjà été donnée, ici ou dans le terminal",
  },

  agents: {
    title: "Sous-agents",
    count: (count: number) => plural(count, "sous-agent", "sous-agents"),
    active: (count: number) => plural(count, "sous-agent au travail", "sous-agents au travail"),
    open: (name: string) => `Voir la conversation de ${name}`,
    back: "Revenir à la conversation",
    unnamed: "Sous-agent",
    self: "Le sous-agent",
    others: (count: number) => (count === 1 ? "1 autre" : `${count} autres`),
    tokens: (count: string) => `${count} tokens`,
    empty: "Ce sous-agent n’a encore rien écrit",
  },

  status: {
    startingTitle: (tool: string) => `${tool} n’est pas encore prêt`,
    startingBody:
      "Il attend peut-être une réponse dans le terminal : dossier à approuver ou connexion au compte.",
    readOnlyTitle: "Questions et autorisations dans le terminal",
    readOnlyBody:
      "Cette session a été ouverte avant l’arrivée du chat. Les prochaines y répondront ici.",
    tooOldTitle: (tool: string) => `Cette version de ${tool} ne permet pas le chat`,
    tooOldBody: "Mettez l’outil à jour dans les réglages, ou continuez dans le terminal.",
    closedTitle: (tool: string) => `${tool} est fermé`,
    closedBody: "La conversation reste lisible. Rouvrez la session pour la continuer.",
    interruptedTitle: "Session interrompue",
    interruptedBody: "Rouvrez-la pour continuer la conversation.",
    agentTooOldTitle: "Le chat demande la dernière version de l’agent",
    agentTooOldBody: "Mettez l’agent à jour dans les réglages, ou continuez dans le terminal.",
    openTerminal: "Ouvrir le terminal",
  },
};
