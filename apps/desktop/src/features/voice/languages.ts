export const LANGUAGES = ["fr", "en", "es", "de", "it", "pt", "nl"];

const names = new Intl.DisplayNames("fr", { type: "language" });

export function languageName(code: string): string {
  const name = names.of(code) ?? code;
  return name.charAt(0).toUpperCase() + name.slice(1);
}
