import { plural } from "./plural";

/** Textes de la fenêtre principale : navigation, sessions, projets et réglages. */
export const shell = {
  nav: {
    label: "Navigation",
    projects: "Projets",
    addProject: "Ajouter un projet",
    outside: "Hors projet",
    allProjects: (count: number) => `Afficher les ${count} autres projets`,
    fewer: "Réduire la liste",
    usage: "Consommation",
    library: "Skills",
    config: "MCP et consignes",
    settings: "Réglages",
    hide: "Masquer la barre latérale",
    show: "Afficher la barre latérale",
    goTo: "Aller à…",
    changes: (count: number) => plural(count, "fichier modifié", "fichiers modifiés"),
    changesShort: (count: number) => `${count} modif.`,
  },

  link: {
    connecting: "Connexion en cours",
    tailscale: "Connecté par Tailscale",
    tunnel: "Connecté par SSH",
    retrying: "Hors ligne, nouvel essai automatique",
    stopped: "Hors ligne",
    offlineTitle: "Serveur hors ligne",
    offlineNew: "Le serveur est hors ligne. Une session s’ouvrira dès son retour.",
    offlineBody: "Vos sessions continuent sur le serveur. Les dernières données restent affichées.",
    retry: "Réessayer maintenant",
  },

  session: {
    kinds: { shell: "Terminal", claude: "Claude Code", codex: "Codex", assistant: "Terminal" },
    otherTool: "Un autre outil",
    active: "actif",
    waiting: "à répondre",
    waitingHint: "Attend votre réponse",
    interrupted: "interrompue",
    tabs: "Sessions ouvertes",
    closeTab: (name: string) => `Fermer l’onglet ${name}`,
    actions: (name: string) => `Actions de la session ${name}`,
    new: "Nouvelle session",
    newIn: (project: string) => `Nouvelle session dans ${project}`,
    what: "Ouvrir avec",
    where: "Dans le projet",
    noProject: "Dossier personnel",
    account: "Compte",
    toInstall: "à installer",
    open: "Ouvrir la session",
    rename: "Renommer",
    renameTitle: "Renommer la session",
    name: "Nom de la session",
    nameMissing: "Donnez un nom à cette session",
    save: "Enregistrer",
    reopen: "Rouvrir",
    end: "Terminer la session",
    endTitle: (name: string) => `Terminer « ${name} » ?`,
    endBody:
      "Le programme en cours s’arrête sur le serveur. Une conversation Claude Code ou Codex reste dans l’historique de l’outil.",
    endHint: "Pour garder la session active, fermez seulement son onglet.",
    inspector: "Modifications du projet",
    mode: "Affichage de la session",
    modes: { chat: "Mode chat", terminal: "Mode terminal" },
    waking: (kind: string, project?: string) =>
      project ? `${kind} s’ouvre dans ${project}` : `${kind} s’ouvre`,
  },

  switch: {
    entry: "Continuer avec un autre compte",
    accounts: "Autres comptes",
    confirm: (account: string) => `Continuer avec ${account}`,
    current: (name: string, account: string) => `« ${name} » utilise le compte ${account}.`,
    limited: (name: string, account: string, when: string | undefined) =>
      `« ${name} » utilise le compte ${account}, qui a atteint sa limite.${when ? ` Il revient ${when}.` : ""}`,
    body: (tool: string, account: string) =>
      `${tool} se ferme, puis reprend la même conversation avec les réglages, les skills et les serveurs MCP du compte ${account}. La conversation est copiée dans le dossier de ce compte.`,
    agents: (count: number) =>
      count === 1 ? "Un sous-agent travaille encore" : `${count} sous-agents travaillent encore`,
    agentsStop: (count: number) =>
      count === 1 ? "Changer de compte l’arrêtera." : "Changer de compte les arrêtera.",
    loggedOut: "déconnecté",
    working: "La session travaille encore",
    waiting: "La session attend votre réponse",
    later: "Vous pourrez changer de compte dès qu’elle aura fini.",
    reached: (account: string, when: string | undefined) =>
      `${account} a atteint sa limite${when ? `, retour ${when}` : ""}`,
    draft: "Continue",
  },

  account: {
    ending: (name: string, days: number) =>
      days === 0
        ? `La connexion de ${name} expire aujourd’hui`
        : `La connexion de ${name} expire dans ${days === 1 ? "un jour" : `${days} jours`}`,
    out: (name: string) => `${name} est déconnecté`,
    body: "Reconnectez-vous pour que vos sessions continuent de répondre.",
    signIn: "Se reconnecter",
  },

  home: {
    title: "Bienvenue sur votre serveur",
    noProject: "Aucun projet pour l’instant",
    noProjectBody:
      "Clonez un dépôt ou créez un dossier. Relay retrouve aussi les projets déjà présents dans vos dossiers.",
    noSession: "Aucune session ouverte",
    noSessionBody: "Lancez un agent ou un terminal. Il continuera sur le serveur, même Mac fermé.",
    chooseRoots: "Choisir mes dossiers",
  },

  project: {
    notGit: "Ce dossier n’est pas suivi par Git.",
    sessions: "Sessions",
    changes: "Modifications",
    history: "Historique des branches",
    branch: "Branche",
    elsewhere: "ouverte ailleurs",
    atWork: "Travail en cours",
    uncommitted: "Pas encore enregistré",
    otherBranches: (count: number) =>
      count === 1 ? "1 autre branche, plus ancienne" : `${count} autres branches, plus anciennes`,
    branches: "Branches",
    worktrees: "Copies de travail",
    clean: "Aucune modification en cours",
    noCommit: "Aucun commit",
    truncated: "Liste limitée aux premiers fichiers.",
    staged: "Prêt pour le commit",
    noUpstream: "Pas encore envoyée",
    upToDate: "À jour",
    ahead: (count: number) => `${count} à envoyer`,
    behind: (count: number) => `${count} à récupérer`,
    current: "actuelle",
    remote: "distante",
    detached: "hors branche",
    main: "principale",
    kinds: {
      added: "Ajouté",
      modified: "Modifié",
      deleted: "Supprimé",
      renamed: "Renommé",
      untracked: "Nouveau",
      conflicted: "En conflit",
    },
    localBranches: "Locales",
    remoteBranches: "Distantes",
  },

  ports: {
    label: "Apps en développement",
    open: (place: string, port: number) => `Ouvrir ${place} dans le navigateur, port ${port}`,
    openShort: (place: string) => `Ouvrir ${place}`,
    hint: (program: string) => `Lancée avec ${program}. S’ouvre dans votre navigateur.`,
    hintNoPage: (program: string) =>
      `Lancée avec ${program}. Répond sans page d’accueil, comme une API.`,
  },

  addProject: {
    title: "Ajouter un projet",
    mode: "Origine du projet",
    clone: "Cloner un dépôt",
    create: "Nouveau dossier",
    url: "Adresse du dépôt",
    urlHint: "Le serveur doit déjà y avoir accès si le dépôt est privé.",
    urlMissing: "Collez l’adresse du dépôt",
    name: "Nom du dossier",
    nameOptional: "Nom du dossier, facultatif",
    nameMissing: "Donnez un nom au dossier",
    root: "Emplacement",
    submitClone: "Cloner le dépôt",
    submitCreate: "Créer le dossier",
    cloning: "Clonage en cours",
    failed: "Le clonage a échoué",
    failedFix: "Vérifiez l’adresse et les accès Git du serveur. Le détail ci-dessous vient de Git.",
    noRoot:
      "Choisissez d’abord le dossier du serveur où ranger vos projets. Il sera créé s’il n’existe pas.",
  },

  settings: {
    title: "Réglages",
    appearance: "Apparence",
    appearances: { system: "Comme le Mac", light: "Clair", dark: "Sombre" },
    server: "Serveur",
    serverName: "Nom affiché",
    address: "Adresse",
    link: "Liaison",
    system: "Système",
    memory: "Mémoire libre",
    disk: "Disque libre",
    of: (free: string, total: string) => `${free} sur ${total}`,
    load: "Processeur",
    uptime: "Agent démarré",
    agent: "Agent Relay",
    agentVersion: (version: string) => `Version ${version}`,
    agentNewer: (current: string, next: string) =>
      current === next
        ? `Version ${current}, nouvelle compilation disponible`
        : `Version ${current}, ${next} disponible`,
    updateAgent: "Mettre à jour l’agent",
    updatingAgent: "Mise à jour de l’agent en cours. Vos sessions continuent.",
    agentUpdated: "Agent à jour",
    agentRolledBack: "La nouvelle version n’a pas démarré, l’ancienne a été remise en place",
    tools: "Outils IA",
    roots: "Dossiers de projets",
    rootsBody: "Relay affiche les dépôts Git trouvés dans ces dossiers.",
    addRoot: "Ajouter un dossier",
    rootPath: "Chemin sur le serveur",
    rootMissing: "Saisissez un chemin, par exemple ~/projets",
    removeRoot: (path: string) => `Ne plus afficher ${path}`,
    devices: "Appareils autorisés",
    thisDevice: "cet appareil",
    lastSeen: (when: string) => `vu ${when}`,
    neverSeen: "jamais connecté",
    revoke: "Révoquer l’accès",
    revokeTitle: (name: string) => `Révoquer l’accès de ${name} ?`,
    revokeBody:
      "Cet appareil ne pourra plus ouvrir vos sessions. Il faudra le configurer de nouveau.",
    app: "Application",
    appVersion: (version: string) => `Relay ${version}`,
    checkUpdate: "Vérifier maintenant",
    upToDate: "Aucune mise à jour trouvée",
    trust: "Approuver les nouveaux dossiers automatiquement",
    trustBody:
      "Claude Code et Codex ne poseront plus la question avant d’ouvrir un dossier depuis Relay. Attention, un dossier peut contenir des réglages qui lancent du code.",
    updatesOff: "Cette version ne cherche pas de mise à jour : aucune adresse n’y est inscrite.",
    remove: "Retirer ce serveur",
    removeBody:
      "Ferme vos sessions, efface l’agent et la clé SSH du serveur, puis oublie ce serveur. Vos projets y restent.",
    removeAction: "Retirer ce serveur…",
  },

  update: {
    available: "Nouvelle mise à jour disponible",
    version: (version: string) =>
      `Relay ${version} s’installe puis se relance. Vos sessions continuent sur le serveur.`,
    install: "Mettre à jour",
    ready: "Mise à jour installée",
    readyBody: (version: string) => `Relay ${version} s’ouvrira au prochain lancement.`,
    relaunch: "Relancer maintenant",
    auto: "Installer les mises à jour automatiquement",
    autoBody:
      "Relay vérifie au démarrage puis toutes les demi-heures. La nouvelle version s’ouvre au lancement suivant.",
    installing: "Téléchargement",
    safe: "Vos sessions continuent sur le serveur pendant la mise à jour.",
    updatingAgent: "Installation en cours. Vos sessions continuent.",
    agent: "Une version plus récente de l’agent est prête",
  },

  palette: {
    label: "Aller à une session, un projet ou une action",
    placeholder: "Session, projet ou action",
    empty: "Aucun résultat",
    sessions: "Sessions",
    projects: "Projets",
    actions: "Actions",
    newIn: (kind: string, project: string) => `${kind} dans ${project}`,
  },
};
