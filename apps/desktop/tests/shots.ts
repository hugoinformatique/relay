import { readFileSync } from "node:fs";
import { catalog } from "./app";

/** Langue des images du site et du README : `SHOTS_LANGUAGE=en` ou `ar`, le français sans elle. */
const language = process.env.SHOTS_LANGUAGE ?? "fr";
export const system = { fr: "fr-FR", en: "en-US", ar: "ar-EG" }[language]!;
export const words = catalog(system);
export const serverName = language === "fr" ? "mon-serveur" : "my-server";

const table =
  language === "fr"
    ? undefined
    : (JSON.parse(
        readFileSync(
          new URL(`../../../crates/merja-client/dev/${language}.json`, import.meta.url),
          "utf8",
        ),
      ) as Record<string, string>);

/** Un texte de la démonstration, tel que le VPS simulé le dit dans cette langue. */
export function demo(french: string): string {
  const said = table ? table[french] : french;
  if (!said) throw new Error(`texte absent de dev/${language}.json : ${french}`);
  return said;
}
