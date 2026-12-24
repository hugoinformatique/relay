import { expect } from "@playwright/test";
import { mkdir, writeFile } from "node:fs/promises";
import { expectScreen, setup, shoot, test } from "./app";

test.use({ demo: true });

test("pulls : se connecter, relire une pull request, puis la fusionner", async ({
  page,
  stage,
}) => {
  await mkdir(`${stage.vps.home}/.demo`, { recursive: true });
  await writeFile(`${stage.vps.home}/.demo/gh-signed-out`, "");
  await setup(page, stage, "done");
  const nav = page.getByRole("navigation", { name: "Navigation" });
  const entry = nav.getByRole("button", { name: /^Pull requests/ });
  await entry.click();
  await shoot(page, "pulls-connexion");
  await page.getByRole("button", { name: "Se connecter à GitHub" }).click();
  await expectScreen(page, "Set up gh as your Git credential helper");
  await shoot(page, "pulls-terminal");
  await page.keyboard.press("Enter");
  await expectScreen(page, "First copy your one-time code");
  await page.keyboard.press("Enter");
  await expectScreen(page, "Authentication complete");
  // GitHub répond : la fenêtre le dit d'elle-même, sans se fermer sous les yeux.
  const signed = page.getByRole("dialog", { name: "Vous êtes connecté à GitHub" });
  await signed.getByRole("button", { name: "Fermer" }).click();

  await expect(page.getByRole("heading", { name: "Une relecture vous attend" })).toBeVisible();
  await expect(entry).toContainText("1 à relire");
  await shoot(page, "pulls-liste");

  await nav
    .getByRole("button", { name: /^atelier-velo/ })
    .first()
    .click();
  await expect(page.getByRole("heading", { name: "Pull requests" })).toBeVisible();
  await shoot(page, "pulls-projet");
  await page.getByRole("button", { name: /^Prévenir par SMS/ }).click();
  await expect(page.getByText("Les 3 vérifications ont réussi")).toBeVisible();
  await expect(page.getByText("Relecture attendue de camille")).toBeVisible();
  // Les règles du dépôt attendent un avis : la fusion n'est pas encore proposée.
  await expect(page.getByRole("button", { name: "Fusionner" })).toHaveCount(0);
  await expect(page.getByText("Merci de décrire")).toHaveCount(0);
  await shoot(page, "pulls-detail");
  await page.getByRole("heading", { name: "Discussion" }).scrollIntoViewIfNeeded();
  await shoot(page, "pulls-discussion");

  await page.getByRole("button", { name: "Donner votre avis" }).click();
  await page
    .getByLabel("Votre message, facultatif")
    .fill("Parfait, avec le samedi pour les lundis.");
  await shoot(page, "pulls-avis");
  await page.getByRole("button", { name: "Publier" }).click();
  await expect(page.getByText("Approuvée par camille")).toBeVisible();
  await expect(entry).not.toContainText("à relire");

  await page.getByRole("button", { name: "Fusionner" }).click();
  const dialog = page.getByRole("dialog", { name: "Fusionner dans main ?" });
  await expect(dialog.getByLabel("Façon de fusionner")).toHaveValue("squash");
  await shoot(page, "pulls-fusion");
  await dialog.getByRole("button", { name: "Fusionner" }).click();
  await expect(page.getByText("Fusionnée dans main")).toBeVisible();

  // La sienne est bloquée : l'IA reçoit une demande déjà écrite, que rien n'envoie à sa place.
  await page.getByRole("button", { name: "Toutes les pull requests" }).click();
  await expect(page.getByRole("button", { name: /^Prévenir par SMS/ })).toHaveCount(0);
  await page.getByRole("button", { name: /^Choisir le vélo/ }).click();
  await expect(page.getByText("sacha demande des changements")).toBeVisible();
  await shoot(page, "pulls-bloquee");
  await page.getByRole("button", { name: "Faire corriger par une IA" }).click();
  await page.getByRole("menuitem", { name: /^Avec Claude Code/ }).click();
  await expect(page.getByRole("textbox", { name: /message/i })).toHaveValue(
    /gh pr checks 12 -R exemple\/atelier-velo/,
  );
});
