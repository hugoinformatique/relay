/**
 * Langue de l'interface. Le cœur la décide : celle du système, ou celle choisie dans les réglages.
 * Les textes se lisent au chargement des modules : `main.tsx` règle la langue d'abord, et en changer recharge la page.
 */
export const LANGUAGES = ["fr", "en", "ar"] as const;
export type Spoken = (typeof LANGUAGES)[number];
export type Language = "system" | Spoken;

/** Chaque langue se nomme elle-même : on la reconnaît sans savoir lire celle affichée. */
export const NAMES: Record<Spoken, string> = {
  fr: "Français",
  en: "English",
  ar: "العربية",
};

const ARABIC = { numberingSystem: "latn", calendar: "gregory" };

let current: Spoken = "fr";

export const spoken = (): Spoken => current;

export function speak(language: Spoken): void {
  current = language;
  document.documentElement.lang = language;
  document.documentElement.dir = rtl() ? "rtl" : "ltr";
}

/** L’interface se lit de droite à gauche. Code, chemins et terminal gardent leur sens. */
export const rtl = (): boolean => current === "ar";

/**
 * Sens d'un titre qui vient de l'app ou de l'utilisateur. Le premier mot ne suffit pas : « MCP والتعليمات »
 * se lit de droite à gauche, même si « MCP » est en lettres latines.
 */
export const direction = (text: string): "rtl" | "ltr" =>
  /[\u0590-\u08ff]/.test(text) ? "rtl" : "ltr";

/** Sans les marques invisibles qui isolent un nom dans une phrase arabe : un agent doit lire un chemin tel quel. */
export const bare = (text: string): string => text.replace(/[\u2068\u2069]/g, "");

/** Les flèches du clavier qui vont vers l’élément suivant et le précédent d’une rangée. */
export const next = () => (rtl() ? "ArrowLeft" : "ArrowRight");
export const previous = () => (rtl() ? "ArrowRight" : "ArrowLeft");

/**
 * Format des dates et des nombres. Celui du système s'il parle la même langue : un Britannique n'écrit
 * pas ses dates comme un Américain. En arabe, chiffres 0 à 9 et calendrier grégorien partout, comme dans
 * les terminaux et sur les pages des fournisseurs que ces nombres doivent rejoindre.
 */
export function locale(): string {
  if (current === "fr") return "fr-FR";
  const system = navigator.languages.find((one) => one.split("-")[0] === current);
  if (current === "ar") return new Intl.Locale(system ?? "ar", ARABIC).toString();
  return system ?? "en-US";
}

/** Horloge de 12 ou 24 heures, comme le système : un Allemand en anglais garde ses 24 heures. */
export function clock(): Intl.DateTimeFormatOptions {
  if (current === "fr") return {};
  const { hourCycle } = new Intl.DateTimeFormat(undefined, { hour: "numeric" }).resolvedOptions();
  return hourCycle ? { hourCycle } : {};
}
