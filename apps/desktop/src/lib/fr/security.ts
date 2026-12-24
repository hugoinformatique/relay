import type { Measure, Schemas } from "../api";

type Phase = Schemas["SecurityPhase"];
interface MeasureText {
  label: string;
  off: string;
  on: (by?: string) => string;
  unknown: (by?: string) => string;
}

const active = (by?: string) => (by ? `Actif, avec ${by}` : "Actif");

const measures: Record<Measure, MeasureText> = {
  ssh: {
    label: "Connexion par clé seulement",
    off: "Les mots de passe sont acceptés, et des robots en essaient.",
    on: () => "SSH refuse les mots de passe.",
    unknown: () => "Relay passe par Tailscale et ne voit pas ce que SSH accepte ailleurs.",
  },
  firewall: {
    label: "Pare-feu",
    off: "Aucun sur ce serveur. Celui de votre hébergeur ne se voit pas d’ici.",
    on: active,
    unknown: (by) =>
      `${by ?? "Un pare-feu"} est en service, sans que Relay puisse dire ce qu’il laisse passer.`,
  },
  bans: {
    label: "Bannissement automatique",
    off: "Rien n’arrête une adresse qui multiplie les essais de connexion.",
    on: active,
    unknown: (by) => `${by ?? "Un outil"} est en service, mais ne semble pas surveiller SSH.`,
  },
  updates: {
    label: "Mises à jour de sécurité",
    off: "Elles attendent que quelqu’un les installe.",
    on: (by) => (by ? `Installées toutes seules, avec ${by}` : "Installées toutes seules"),
    unknown: () => "État inconnu.",
  },
};

const password =
  "Tapez votre mot de passe du serveur, puis Entrée. Rien ne s’affiche pendant la saisie et Relay ne l’enregistre pas. Fermer cette fenêtre annule les réglages.";
const phases: Record<Phase, string> = {
  applying: "Protection du serveur",
  confirm: "Relay vérifie votre accès",
  done: "Les réglages sont en place",
  undone: "Le serveur est revenu en arrière",
  cancelled: "Rien n’a été changé",
  failed: "Les réglages n’ont pas pu être posés",
};

export const security = {
  section: "Protection du serveur",
  measures,
  ports: "Ports à laisser ouverts",
  portsBody: "Le reste se ferme à Internet. SSH, que Relay utilise, reste ouvert.",
  udp: (port: number) => `${port} UDP`,
  unnamed: "programme inconnu",
  docker: "Docker passe à côté du pare-feu",
  dockerBody:
    "Un port publié par un conteneur reste visible de tous. Publiez-le sur 127.0.0.1 pour le garder privé.",
  key: "Gardez un second accès",
  keyBody:
    "On n’entre plus qu’avec une clé, comme celle de ce Mac. Vérifiez d’abord que la console de secours de votre hébergeur s’ouvre.",
  obstacles: {
    system: {
      title: "À régler vous-même sur ce serveur",
      body: "Relay sait poser ces réglages sur Debian et Ubuntu seulement.",
    },
    admin: {
      title: "Ces réglages demandent un administrateur",
      body: "Votre compte ne semble pas l’être. Transmettez le script à la personne qui gère ce serveur.",
    },
  } satisfies Record<Schemas["Obstacle"], { title: string; body: string }>,
  phases,
  help: {
    applying: password,
    confirm:
      "Rien à faire : Relay se reconnecte pour vérifier votre accès. Gardez cette fenêtre ouverte. Sans réponse en trois minutes, le serveur revient en arrière.",
    done: "",
    undone:
      "Aucune nouvelle connexion n’a abouti. SSH et le pare-feu sont comme avant, votre accès est intact.",
    cancelled: "Vos réglages sont restés les mêmes.",
    failed: "Le détail est dans le terminal. SSH et le pare-feu n’ont pas été touchés.",
  } satisfies Record<Phase, string>,
  after: {
    applying: "Le terminal s’est fermé avant la fin. SSH et le pare-feu reviennent comme avant.",
    confirm: "Le terminal s’est fermé avant la fin. SSH et le pare-feu reviennent comme avant.",
    done: "",
    undone:
      "Aucune nouvelle connexion n’a abouti. SSH et le pare-feu sont comme avant, votre accès est intact. Réessayez avec un réglage à la fois pour trouver celui qui bloque.",
    cancelled: "Vos réglages sont restés les mêmes.",
    failed: "SSH et le pare-feu n’ont pas été touchés. Réessayez dans quelques minutes.",
  } satisfies Record<Phase, string>,
  notes: {
    firewall_kept: "Un pare-feu était déjà réglé sur ce serveur : Relay l’a laissé tel quel.",
    bans_kept: "Le bannissement a déjà ses propres réglages : Relay les a laissés tels quels.",
    ssh_kept: "SSH suit déjà des règles particulières : Relay les a laissées telles quelles.",
    ssh_refused: "SSH a refusé les nouveaux réglages : il garde les siens.",
    firewall_refused: "Le pare-feu n’a pas démarré sur ce serveur : il est resté arrêté.",
    bans_refused: "fail2ban n’a pas démarré : son réglage a été retiré.",
  } as Record<string, string>,
  reboot: "Un redémarrage du serveur est attendu pour finir ses mises à jour.",
  script: "Lire le script avant de le lancer",
  submit: "Protéger le serveur",
};
