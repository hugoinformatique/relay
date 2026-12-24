import { plural } from "./plural";

/** Ce que chaque outil demande à son premier lancement. */
const access: Record<string, string | undefined> = {
  antigravity: "avec votre compte",
  gemini: "clé d’API Gemini ou licence d’entreprise",
  vibe: "compte ou clé d’API",
  kimi: "abonnement Kimi ou clé d’API",
  qwen: "abonnement Qwen ou clé d’API",
  grok: "remplace Cursor, compte ou clé d’API",
  copilot: "abonnement Copilot",
  kiro: "compte Kiro",
  junie: "abonnement ou clé d’API",
  devin: "compte Devin",
  amp: "avec votre compte",
  droid: "avec votre compte",
  auggie: "avec un abonnement",
  opencode: "modèle gratuit pour commencer",
  goose: "fournisseur de votre choix",
  cline: "compte ou clé d’API",
  kilo: "modèles gratuits pour commencer",
  crush: "clé d’API de votre choix",
  pi: "fournisseur de votre choix",
};

export const assistants = {
  more: (count: number) => `Choisir parmi ${plural(count, "autre outil", "autres outils")}`,
  about:
    "Chacun s’ouvre dans son terminal et continue quand ce Mac est fermé. Le chat et la consommation restent propres à Claude Code et Codex.",
  ownModel: "Avec le compte de leur éditeur",
  anyModel: "Avec le modèle de votre choix",
  install: "Installer",
  next: "Installé. Ouvrez-le depuis « Nouvelle session », il vous guidera pour vous connecter.",
  updateNamed: (name: string) => `Mettre à jour ${name}`,
  access,
};
