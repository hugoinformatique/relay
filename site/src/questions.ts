import { site } from "./site.config.ts";

/**
 * Les questions, leurs réponses, et d'autres mots qui mènent à la même réponse.
 * Chaque réponse vient de la documentation de l'app : à relire quand elle change.
 */
const written = [
  [
    "Relay est-il gratuit ?",
    `Oui. ${
      site.code
        ? "C’est un logiciel libre, sous licence Apache 2.0."
        : "Le code sera ouvert en même temps que le téléchargement, sous licence Apache 2.0."
    } Vous payez seulement votre serveur et vos abonnements IA.`,
    "prix coute couter cout tarif combien payer payant argent euro licence libre open source github",
  ],
  [
    "Que se passe-t-il quand je ferme le Mac ?",
    "Rien ne s’arrête. Vos sessions tournent sur le serveur : ni la veille ni une coupure de réseau ne les interrompent. À la réouverture, vous retrouvez l’écran là où il en est.",
    "fermer capot eteindre eteint veille dormir nuit couper coupure wifi reseau internet continue arrete deconnecte",
  ],
  [
    "Et si le serveur redémarre ?",
    "Les programmes en cours s’arrêtent, comme sur n’importe quelle machine. Relay sait ensuite rouvrir votre conversation Claude Code ou Codex.",
    "redemarrage reboot redemarrer plante planter crash panne perdre session reprendre",
  ],
  [
    "Quel serveur choisir ?",
    "Une machine Linux accessible en SSH, avec au moins 4 Go de mémoire pour Claude Code et plutôt 8 Go pour Codex. Décrivez vos projets : Relay estime la taille et compare des offres. Il n’y a aucun lien rémunéré aujourd’hui.",
    "hebergeur vps louer location ovh ovhcloud scaleway hetzner memoire ram processeur taille puissance debian ubuntu configuration minimum",
  ],
  [
    "Un Mac mini peut-il servir de serveur ?",
    "Pas encore. Le serveur doit tourner sous Linux, qu’il soit loué ou posé chez vous.",
    "studio maison local chez moi raspberry nas",
  ],
  [
    "Quels outils IA fonctionnent ?",
    "Claude Code et Codex ont leur chat et leur suivi de consommation. Les autres, comme Gemini CLI, Mistral Vibe ou OpenCode, s’ouvrent dans un terminal.",
    "claude codex gemini mistral opencode openai anthropic chatgpt cursor copilot modele compatible marche ollama agent terminal",
  ],
  [
    "Que faire quand un compte atteint sa limite ?",
    "Vous continuez la même conversation avec un autre de vos comptes Claude Code ou Codex. Rien ne bascule tout seul. Vérifiez que les conditions de l’éditeur permettent votre usage.",
    "limites quota plusieurs comptes abonnement abonnements max pro bascule changer consommation bloque",
  ],
  [
    "Quand arrivent Windows et l’iPhone ?",
    "Plus tard, comme l’Apple Watch. Relay commence par le Mac et aucune date n’est fixée.",
    "pc linux ios ipad android telephone mobile montre watch apple version date sortie prevu disponible",
  ],
  [
    "Par où passe mon code ?",
    "De votre serveur à l’outil IA que vous avez choisi, comme sans Relay. L’app parle directement à votre serveur, par SSH ou Tailscale, et n’envoie aucune statistique d’usage.",
    "donnees vie privee confidentialite confidentiel prive espionner collecte statistiques telemetrie rgpd cloud intermediaire chiffre",
  ],
  [
    "Mon mot de passe est-il enregistré ?",
    "Jamais. Relay s’en sert une fois, pour déposer sa propre clé SSH. Cette clé et le jeton de l’agent restent dans le Trousseau du Mac.",
    "mdp password secret secrets cle ssh jeton trousseau identifiants stocke connexion",
  ],
  [
    "Faut-il installer Tailscale ?",
    "Non. Relay l’utilise s’il est présent sur le Mac et sur le serveur. Sinon, il passe par un tunnel SSH.",
    "vpn tunnel reseau prive port obligatoire",
  ],
  [
    "Et si je perds mon Mac ?",
    "Vos projets restent sur le serveur. Pour y entrer, il faut une autre clé ajoutée à l’avance ou la console de votre hébergeur. Gardez toujours ce second accès.",
    "vole vol perdu casse casser changer nouvel ordinateur acces secours",
  ],
  [
    "Le pare-feu protège-t-il aussi Docker ?",
    "Non. Docker passe à côté : un port publié par un conteneur reste visible de tous. Publiez-le sur 127.0.0.1 pour le garder privé.",
    "firewall ufw conteneur containers port ports ouvert securite pirate attaque",
  ],
  [
    "Comment retirer Relay d’un serveur ?",
    "« Retirer ce serveur », dans les réglages, ferme les sessions, désinstalle l’agent et retire la clé SSH. Vos projets restent en place.",
    "supprimer desinstaller enlever effacer annuler desinstallation",
  ],
  [
    "Pourquoi macOS bloque la première ouverture ?",
    "Relay n’a pas encore de certificat Apple. Dans les Réglages Système, « Confidentialité et sécurité », choisissez « Ouvrir quand même ».",
    "gatekeeper certificat signature developpeur identifie endommage ouvrir lancer installer securite notarise",
  ],
  [
    "Qu’est-ce qui reste à vérifier ?",
    "Relay est une version à essayer. Elle est testée sous Linux et a été compilée puis lancée sur un MacBook Air M1, jusqu’à la configuration d’un serveur Debian. Restent à vérifier sur un vrai Mac le chat de bout en bout, les autres outils, l’icône de la barre de menus et la mise à jour de l’app. La protection du serveur a été essayée sur des machines de test Debian et Ubuntu, pas encore chez un hébergeur. Les serveurs ARM et le passage entre deux vrais abonnements n’ont pas encore été essayés.",
    "stable beta teste test bug bugs fiable pret version arm avancement etat",
  ],
] as const;

const spaced = (text: string) => text.replace(/ ([?:;»])/g, "\u00a0$1").replace(/« /g, "«\u00a0");

export const questions = written.map(([question, answer, words]) => ({
  question: spaced(question),
  answer: spaced(answer),
  words,
}));
