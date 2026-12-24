export const usage = {
  title: "Consommation",
  loading: "Chargement de la consommation",
  offlineStale: "Ces chiffres datent de la dernière connexion au serveur.",
  offlineEmpty: "La consommation s’affichera dès que le serveur répondra de nouveau.",
  indexing: "Lecture de l’historique en cours",
  indexingBody: "Les chiffres sont partiels et se complètent tout seuls.",
  noAccounts: "Aucun compte à suivre",
  noAccountsBody: "Installez Claude Code ou Codex sur le serveur pour voir leur consommation.",

  quota: {
    short: { 300: "5 h", 10080: "7 j" },
    spans: { 300: "5 heures", 10080: "7 jours" },
    used: (share: string, span: string, when: string | undefined) =>
      `${share} des ${span} utilisés${when ? `, se renouvelle ${when}` : ""}`,
    renewed: (span: string) => `Fenêtre de ${span} renouvelée`,
    unknown: (span: string) => `Fenêtre de ${span}, limites pas encore connues`,
    reached: (when: string | undefined) =>
      when ? `Limite atteinte, retour ${when}` : "Limite atteinte",
    reachedShort: (when: string | undefined) =>
      when ? `Limite, retour ${when}` : "Limite atteinte",
    change: (account: string) => `Compte ${account}, changer de compte`,
    seeUsage: "Voir la consommation",
    main: "Principal",
    advised: "conseillé",
    expiring: (span: string, minutes: number, rest: string) => {
      const hours = Math.floor(minutes / 60);
      const left =
        minutes < 60
          ? `${minutes} min`
          : hours < 24
            ? `${hours} h ${String(minutes % 60).padStart(2, "0")}`
            : `${Math.floor(hours / 24)} j ${hours % 24} h`;
      return `Conseillé : les ${span} se renouvellent dans ${left}, reste ${rest}`;
    },
    room: (rest: string) => `Conseillé : le plus de marge, ${rest} restants`,
    least: (rest: string) => `Conseillé faute de mieux : il reste ${rest}`,
    noLimits: "Conseillé : les autres n’ont presque plus de marge",
    others: "Conseillé : les autres comptes sont à leur limite",
    blocked: (when: string | undefined) =>
      when
        ? `Tous vos comptes sont à leur limite, celui-ci revient ${when}`
        : "Tous vos comptes sont à leur limite",
  },

  limits: "Limites de vos abonnements",
  plan: (plan: string) => `Abonnement ${plan}`,
  window: (minutes: number) => {
    if (minutes % 1440 === 0) return `Fenêtre de ${minutes / 1440} jours`;
    if (minutes % 60 === 0) return `Fenêtre de ${minutes / 60} heures`;
    return `Fenêtre de ${minutes} minutes`;
  },
  used: "utilisés",
  meter: (account: string, window: string) => `${account}, ${window.toLowerCase()}`,
  near: "Proche de la limite",
  critical: "Limite presque atteinte",
  reached: "Limite atteinte",
  resets: (when: string) => `Remise à zéro ${when}`,
  resetUnknown: "Heure de remise à zéro inconnue",
  renewed: "Renouvelée",
  renewedBody: "La fenêtre s’est renouvelée depuis le dernier relevé.",
  missingWindow: "Pas de relevé en cours pour cette fenêtre.",
  limitsMissing: "Limites indisponibles",
  limitsWhy: {
    claude: "Elles apparaissent après une première réponse de Claude Code lancé depuis Relay.",
    codex: "Elles apparaissent après une session Codex.",
  },
  observed: (ago: string) => {
    if (ago === "à l’instant" || ago === "hier") return `Relevé ${ago}`;
    return /(min|h)$/.test(ago) ? `Relevé il y a ${ago}` : `Relevé le ${ago}`;
  },

  savings: {
    title: "Consommer moins",
    cached:
      "de ce que vos agents relisent vient du cache, à prix réduit. À chaque réponse, un agent relit toute la conversation. Elle se compte en tokens, des morceaux de mots.",
    restore: "Rétablir",
    restored: (name: string) => `${name} est retiré. Les prochaines sessions en profiteront.`,
    calm: "Rien à corriger : vos réglages laissent le cache travailler.",
    where: (name: string, path: string) => `Le réglage ${name}, dans ${path}, sera retiré.`,
    byHand: (name: string, path: string, line: number | undefined) =>
      `Retirez ${name} à la main, dans ${path}${line ? `, ligne ${line}` : ""}.`,
    settings: {
      cache_off: {
        title: "Le cache est coupé",
        body: "Vos agents relisent tout au plein tarif.",
      },
      cache_short: {
        title: "Le cache s’efface au bout de 5 minutes",
        body: "D’origine, Claude Code choisit la durée adaptée à votre compte.",
      },
      tools_upfront: {
        title: "Tous vos outils MCP sont décrits à chaque message",
        body: "D’origine, Claude Code ne les charge qu’en cas de besoin.",
      },
      compaction_off: {
        title: "Les longues conversations ne sont plus résumées",
        body: "D’origine, Claude Code les résume avant qu’elles débordent.",
      },
      long_instructions: { title: "", body: "" },
    },
    habits: {
      long: {
        title: "Vos conversations sont longues",
        body: (average: string) =>
          `Chaque réponse fait relire ${average} tokens en moyenne. Pour un nouveau sujet, ouvrez une nouvelle conversation. Pour continuer le même, tapez /compact : l’agent garde un résumé.`,
      },
      pauses: {
        title: "Les longues pauses font tout relire",
        body: (times: number, tokens: string) =>
          `${times} ${times > 1 ? "reprises ont" : "reprise a"} fait relire ${tokens} tokens sans cache. Il s’efface après environ une heure sans message avec un abonnement, 5 minutes avec une clé d’API. Tapez /compact avant de vous absenter.`,
      },
      switches: {
        title: "Changer de modèle en cours de route fait tout relire",
        body: (times: number, tokens: string) =>
          `${times} ${times > 1 ? "changements ont" : "changement a"} fait relire ${tokens} tokens sans cache. Choisissez le modèle au début de la conversation.`,
      },
    },
    instructions: {
      user: "Vos consignes générales sont longues",
      project: (name: string) => `Les consignes de ${name} sont longues`,
      body: (lines: number) =>
        `Elles comptent ${lines} lignes, relues à chaque conversation. Claude Code conseille d’en garder moins de 200.`,
      ask: "Demander à Claude",
      draft: (path: string) =>
        `Le fichier ${path} dépasse 200 lignes et tu le relis à chaque conversation. Propose-moi une version plus courte qui garde toutes les règles utiles, et montre-moi ce que tu retires avant de modifier le fichier.`,
    },
  },

  daily: "Tokens par jour",
  period: "Période",
  days: (count: number) => `${count} jours`,
  total: (total: string, days: number) => `${total} tokens sur ${days} jours`,
  empty: (days: number) => `Aucun token relevé sur ${days} jours`,
  emptyBody: "Les tokens apparaissent après une première réponse de Claude Code ou de Codex.",
  chart: "Tokens par jour, flèches gauche et droite pour parcourir les jours",
  dayNone: "aucune donnée",
  dayTotal: (total: string) => `${total} tokens`,
  breakdown: "Répartition par compte",
  account: "Compte",
  allAccounts: "Tous les comptes",
  input: "Entrée",
  output: "Sortie",
  cacheRead: "Cache lu",
  cacheWrite: "Cache écrit",
  sum: "Total",
  noData: "indisponible",

  projects: "Par projet",
  outside: "Hors projet",
  lessThanOne: "moins de 1 %",

  sessions: "Sessions en cours",
  noSessions: "Aucune session d’agent en cours",
  unnamed: "Session sans nom",
  context: "Contexte utilisé",
  contextMeter: (name: string) => `Contexte utilisé par ${name}`,
  contextHigh: "Contexte presque plein",
  model: "Modèle",
  tokens: "Tokens",
  cost: "Valeur au tarif de l’API",
  costIncluded: "Comprise si vous avez un abonnement",
};
