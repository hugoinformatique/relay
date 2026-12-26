import { plural } from "./plural";

/** Résumé du jour. */
export const today = {
  previous: "Jour précédent",
  next: "Jour suivant",
  loading: "Lecture de la journée",
  offline: "Le résumé s’affichera dès que le serveur répondra de nouveau.",
  outdated: "Mettez l’agent à jour pour lire le résumé du jour",
  empty: "Rien ce jour-là",
  emptyBody: "Aucune conversation, aucun commit et aucune tâche programmée.",
  states: {
    working: "travaille",
    waiting: "attend votre réponse",
    limited: "limite atteinte",
    done: "terminé",
  },
  asked: "Demande",
  answered: "Réponse",
  unnamed: "Conversation sans nom",
  commits: "Commits",
  moreCommits: (count: number) => plural(count, "autre commit", "autres commits"),
  elsewhere: "Hors projet",
  routines: "Tâches programmées",
  usage: "Consommation",
  unknownAccount: "Compte retiré",
  failures: {
    conversation_not_found: {
      what: "Cette conversation est introuvable",
      fix: "Son journal a été effacé du serveur.",
    },
    folder_missing: {
      what: "Le dossier de cette conversation n’existe plus",
      fix: "Sans lui, l’outil ne peut pas la reprendre.",
    },
  },
};
