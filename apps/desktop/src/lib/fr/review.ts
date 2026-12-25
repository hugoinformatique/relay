import { plural } from "./plural";

const files = (count: number) => plural(count, "fichier", "fichiers");

export const review = {
  open: "Relire et enregistrer",
  copy: (branch: string) => `Relire la copie ${branch}`,
  title: "Relire avant d’enregistrer",
  loading: "Lecture des modifications",
  backTo: (name: string) => `Retour à ${name}`,
  where: (project: string) => `Dans ${project}, sur la branche`,
  detached: (project: string) => `Dans ${project}, sans branche`,
  again: "Relire les fichiers",
  working: "L’agent travaille encore",
  workingBody: "Ses prochaines modifications n’apparaîtront ici qu’après une nouvelle lecture.",
  unfinished: "Une fusion est à terminer",
  unfinishedBody:
    "Terminez-la dans le terminal, ou demandez-le à l’agent. Vous pourrez ensuite enregistrer d’ici.",
  clean: "Tout est enregistré",
  cleanBody: "Les prochaines modifications apparaîtront ici.",
  files,
  chosen: (count: number, total: number) =>
    count === total ? files(total) : `${files(count)} sur ${total}`,
  all: "Choisir tous les fichiers",
  choose: (path: string) => `Enregistrer ${path}`,
  unfold: "Tout déplier",
  fold: "Tout replier",
  from: (path: string) => `Avant : ${path}`,
  cut: "La liste est trop longue pour être affichée en entier. Le reste se relira après ce premier commit.",
  tooBig: "Trop long pour être affiché ici. Ouvrez-le sur le serveur.",
  noPreview: "Aucun texte à montrer : fichier vide, binaire ou simplement renommé.",
  fix: "Demander une correction",
  fixDraft: (path: string) => `Dans ${path} : `,
  message: "Message du commit",
  example: "Ce que ces modifications changent",
  save: (count: number) => `Enregistrer ${files(count)}`,
  local: "Le commit reste sur le serveur. Rien n’est envoyé à GitHub.",
  saved: (hash: string) => `Enregistré dans le commit ${hash}`,
  askFix: "Demander à l’agent",
  refusedDraft: (reason: string) =>
    `Le commit est refusé par les contrôles du projet. Corrige ce qui bloque, sans enregistrer :\n\n${reason}`,
};
