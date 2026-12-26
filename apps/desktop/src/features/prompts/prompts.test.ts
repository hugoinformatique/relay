import { expect, test } from "vitest";
import { added, offered, type SavedPrompt } from "./prompts";

const prompt = (name: string, project_path: string | null = null): SavedPrompt => ({
  id: name,
  name,
  text: `${name} en détail`,
  project_path,
  created_at_ms: 1,
});

test("celles du projet d’abord, celles d’un autre projet jamais", () => {
  const all = [
    prompt("Partout"),
    prompt("Atelier", "/p/atelier"),
    prompt("Facture", "/p/facturation"),
    prompt("Voisin", "/p/atel"),
  ];
  const names = (folders: string[], typed = "") =>
    offered(all, folders, typed).map(({ name }) => name);
  expect(names(["/p/atelier/src"])).toEqual(["Atelier", "Partout"]);
  expect(names(["/home/x"])).toEqual(["Partout"]);
  // Une copie de travail est hors du dossier du projet : la session dit le projet.
  expect(names(["/p/facturation", "/copies/hiver"])).toEqual(["Facture", "Partout"]);
  // Sans accents ni majuscules, tous les mots.
  expect(names(["/p/atelier"], "DETAIL atel")).toEqual(["Atelier"]);
});

test("choisir n’efface jamais un brouillon", () => {
  expect(added("", "Lance les tests")).toBe("Lance les tests");
  expect(added("Avant tout \n", "Lance les tests")).toBe("Avant tout\n\nLance les tests");
});
