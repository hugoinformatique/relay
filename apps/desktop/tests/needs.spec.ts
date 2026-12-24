import { existsSync, readFileSync } from "node:fs";
import { expect } from "@playwright/test";
import { expectScreen, setup, test } from "./app";

test.use({ bare: true });

test("un serveur nu se complète avec une seule commande", async ({ page, stage }) => {
  await setup(page, stage, "agent");
  await page.getByRole("button", { name: "Installer l’agent" }).click();
  const notice = page.getByText("Une commande reste à lancer sur le serveur");
  await expect(notice).toBeVisible();
  const command = "sudo apt-get update && sudo apt-get install -y ca-certificates git curl";
  await expect(page.getByText(command)).toBeVisible();
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/n1-manque.png` });

  // Sans y toucher, l'étape suivante rappelle seulement ce qui la bloque.
  await page.getByRole("button", { name: "Continuer", exact: true }).click();
  await page.getByRole("heading", { name: "Protégez votre serveur" }).waitFor();
  await page.getByRole("button", { name: /^(Plus tard|Continuer)$/ }).click();
  await expect(notice).toBeVisible();

  await page.getByRole("button", { name: "Ouvrir un terminal" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("heading", { name: "Préparation du serveur" })).toBeVisible();
  await expectScreen(page, "Mot de passe de demo");
  await expectScreen(page, command.slice(0, 40));
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/n2-terminal.png` });
  await expect(page.locator(".xterm-helper-textarea:focus")).toBeAttached();
  await page.keyboard.type("secret\n");
  await expect(dialog.getByRole("heading", { name: "Le serveur est complet" })).toBeVisible();
  // Le shell qui reste ouvert redemande le mot de passe.
  await expect.poll(() => existsSync(`${stage.vps.home}/.outils/ouvert`)).toBe(false);
  expect(readFileSync(`${stage.vps.home}/.outils/sudo.txt`, "utf8").trim().split("\n")).toEqual([
    "apt-get update",
    "apt-get install -y ca-certificates git curl",
  ]);

  await dialog.getByRole("button", { name: "Fermer" }).click();
  await expect(dialog).toBeHidden();
  await expect(notice).toBeHidden();
  await expect(page.locator("h1")).toBeFocused();
});
