/** Textes de la recherche dans les conversations. */
export const search = {
  placeholder: "Session, projet, action ou mots d’une conversation",
  heading: "Dans les conversations",
  searching: "Recherche dans les conversations",
  none: "Aucune conversation ne contient ces mots",
  partial: "Les plus anciennes n’ont pas été lues",
  unnamed: "Conversation sans nom",
  unknownDate: "date indisponible",
  unknownProject: "dossier indisponible",
  opening: "Réouverture de la conversation",
  you: "Vous",
  agent: "L’agent",
};

export const searchFailures = {
  query_too_short: {
    what: "La recherche est trop courte",
    fix: "Tapez au moins trois caractères.",
  },
  query_too_long: {
    what: "La recherche est trop longue",
    fix: "Gardez quelques mots, deux cents caractères au plus.",
  },
  conversation_not_found: {
    what: "Cette conversation n’est plus sur le serveur",
    fix: "Son journal a été supprimé. Relancez la recherche.",
  },
  folder_missing: {
    what: "Le dossier de cette conversation n’existe plus",
    fix: "Elle ne peut pas être rouverte sans lui.",
  },
};
