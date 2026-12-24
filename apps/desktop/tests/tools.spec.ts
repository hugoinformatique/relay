import { chmodSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect } from "@playwright/test";
import { expectScreen, setup, test } from "./app";

test.use({ demo: true });

test("outils : un outil d'un autre éditeur s'ouvre dans son terminal, sans chat", async ({
  page,
  stage,
}) => {
  const goose = join(stage.vps.home, ".local/bin/goose");
  writeFileSync(
    goose,
    `#!/bin/sh
[ "$1" = --version ] && echo " 1.64.0" && exit
echo "Faux Goose pour la démonstration"; exec sleep 600
`,
  );
  chmodSync(goose, 0o755);
  await setup(page, stage, "done");

  await page.getByRole("button", { name: "Réglages" }).click();
  await expect(page.getByRole("listitem").filter({ hasText: "Goose" })).toContainText(
    "Version 1.64.0",
  );
  // Les autres restent repliés jusqu'à ce qu'on les demande.
  const gemini = page.getByRole("button", { name: "Installer Gemini CLI" });
  await expect(gemini).toBeHidden();
  await page.getByText(/^Choisir parmi \d+ autres outils$/).click();
  await expect(gemini).toBeVisible();
  await expect(page.getByRole("heading", { name: "Avec le modèle de votre choix" })).toBeVisible();
  // Chaque outil porte le logo de son éditeur, sauf celui qui n'en publie pas.
  const rows = page.getByRole("listitem").filter({ has: page.getByRole("button") });
  await expect(rows.filter({ hasText: "Mistral Vibe" }).locator("[data-logo=vibe]")).toBeVisible();

  await page.getByRole("button", { name: "Nouvelle session", exact: true }).first().click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("radio", { name: "Goose" }).click();
  await expect(dialog.getByRole("radiogroup", { name: "Affichage de la session" })).toHaveCount(0);
  await dialog.getByRole("button", { name: "Ouvrir la session" }).click();
  await expectScreen(page, "Faux Goose pour la démonstration");
  await expect(page.getByRole("tab", { name: /^Goose/ })).toBeVisible();
  await expect(page.getByRole("radio", { name: "Mode chat" })).toHaveCount(0);
});
