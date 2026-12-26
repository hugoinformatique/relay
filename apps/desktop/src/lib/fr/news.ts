import type { Kind } from "@/features/news/notes";

export const news = {
  heading: "Quoi de neuf",
  open: "Nouveautés",
  preview: "Voir ce qui change",
  version: (version: string, date: string) => `${version}, ${date}`,
  kinds: {
    better: "Amélioré",
    fixed: "Corrigé",
    security: "Sécurité",
  } satisfies Record<Exclude<Kind, "new">, string>,
  phone: "Sur l’iPhone",
  earlier: (version: string) => `Version ${version}`,
  try: "Essayer",
  tryLabel: (title: string) => `Essayer : ${title}`,
  all: "Toutes les versions",
  done: "Continuer",
};
