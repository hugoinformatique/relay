import { expect, test } from "vitest";
import { sourceOf } from "./source";

test("un dépôt se reconnaît sous toutes les formes que l'on copie", () => {
  for (const input of [
    "acme/skills",
    " https://github.com/acme/skills ",
    "https://github.com/acme/skills.git",
    "https://github.com/acme/skills/tree/main/skills/devis",
    "www.github.com/acme/skills?tab=readme",
    "git@github.com:acme/skills.git",
    "https://skills.sh/acme/skills/devis",
    "npx skills add acme/skills",
    "npx -y skills@latest add https://github.com/acme/skills --skill devis",
  ]) {
    expect(sourceOf(input), input).toBe("acme/skills");
  }
});

test("une recherche reste une recherche", () => {
  for (const input of [
    "",
    "interface",
    "tests web",
    "acme/",
    "/skills",
    "acme/..",
    "https://exemple.fr/a/b",
  ]) {
    expect(sourceOf(input), input).toBeNull();
  }
});
