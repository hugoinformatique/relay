/** Ce que la personne veut faire de son serveur. */
export interface Plan {
  projects: "one" | "few" | "many";
  database: boolean;
  browser: boolean;
}

export const SIZES = [4, 8, 16, 32] as const;
export type Size = (typeof SIZES)[number];

/** Cœurs habituels d'un VPS de cette taille. */
export const CORES: Record<Size, number> = { 4: 2, 8: 4, 16: 6, 32: 8 };

// Estimation de Relay, en Go. Un serveur de développement Next.js a été relevé à 1,9 Go et une
// session d'agent à moins de 0,2 Go ; Claude Code demande 4 Go au minimum, Codex en conseille 8.
const SYSTEM = 1.5;
const PROJECT = 1.75;
const DATABASE = 0.5;
const BROWSER = 1.5;
const MARGIN = 1.2;
const COUNT = { one: 1, few: 2.5, many: 5 };

export function sizeOf({ projects, database, browser }: Plan): Size {
  const each = PROJECT + (database ? DATABASE : 0);
  const need = (SYSTEM + COUNT[projects] * each + (browser ? BROWSER : 0)) * MARGIN;
  return SIZES.find((size) => size >= need) ?? 32;
}

const DATABASE_WORDS =
  /\b(?:base de donnees|bdd|docker|conteneurs?|postgres\w*|mysql|mariadb|mongo\w*|redis|supabase|wordpress|prestashop|woocommerce|n8n|odoo|laravel|strapi|directus|reservations?|comptes? (?:clients?|utilisateurs?)|boutique|e-?commerce)\b/;
const BROWSER_WORDS =
  /\b(?:playwright|cypress|puppeteer|selenium|tests? (?:de bout en bout|e2e|navigateur|dans un navigateur)|e2e|captures? d'ecran|scraping)\b/;
const GPU_WORDS =
  /\b(?:ollama|llama|lm studio|vllm|gpu|cuda|stable diffusion|comfyui|modeles? (?:d'ia )?en local|ia en local|llm en local)\b/;
const MANY_WORDS =
  /\b(?:quatre|cinq|six|sept|huit|neuf|dix|[4-9]|[1-9]\d)\s+(?:\w+\s+)?(?:projets?|sites?|apps?|applications?)\b/;
const FEW_WORDS =
  /\b(?:deux|trois|2|3|plusieurs|quelques)\s+(?:\w+\s+)?(?:projets?|sites?|apps?|applications?)\b/;

/** Ce qu'une description en quelques mots laisse deviner. Tout reste modifiable ensuite. */
export function understand(text: string): Partial<Plan> & { gpu: boolean } {
  const plain = text
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .replace(/’/g, "'")
    .toLowerCase();
  return {
    ...(DATABASE_WORDS.test(plain) && { database: true }),
    ...(BROWSER_WORDS.test(plain) && { browser: true }),
    ...(MANY_WORDS.test(plain)
      ? { projects: "many" as const }
      : FEW_WORDS.test(plain) && { projects: "few" as const }),
    gpu: GPU_WORDS.test(plain),
  };
}
