import { expect } from "@playwright/test";
import { rm } from "node:fs/promises";
import { setup, shoot, test } from "./app";

test.use({ demo: true });

test("tâches : programmer, lancer, lire le passage, arrêter, voir un échec, supprimer", async ({
  page,
  stage,
}) => {
  await setup(page, stage, "done");
  const nav = page.getByRole("navigation", { name: "Navigation" });
  await nav.getByRole("button", { name: "Tâches programmées" }).click();
  await expect(page.getByRole("heading", { name: "Aucune tâche programmée" })).toBeVisible();
  await shoot(page, "routines-vide");

  await page.getByRole("button", { name: "Programmer une tâche" }).click();
  const form = page.getByRole("dialog", { name: "Programmer une tâche" });
  await form.getByRole("button", { name: "Programmer", exact: true }).click();
  await expect(form.getByText("Donnez un nom à cette tâche")).toBeVisible();
  await form.getByLabel("Nom").fill("Revue du matin");
  await form.getByLabel("Demander").fill("Relis les commits d’hier et signale les oublis.");
  await form.getByLabel("Dans", { exact: true }).selectOption({ label: "facturation" });
  await expect(form.getByRole("status")).toContainText(/Prochain passage .* à 09:00/);
  await expect(form.getByText(/les autorisations de l’outil attendront/)).toBeVisible();
  await form.getByRole("radio", { name: "Chaque mois" }).click();
  await form.getByLabel("Jour du mois").selectOption("31");
  await expect(form.getByText("Un mois plus court passe son dernier jour.")).toBeVisible();
  await form.getByRole("radio", { name: "Certains jours" }).click();
  await shoot(page, "routines-reglage");
  await form.getByRole("button", { name: "Programmer", exact: true }).click();

  const row = page.getByRole("main").getByRole("button", { name: /^Revue du matin/ });
  await expect(row).toContainText("Tous les jours à 09:00");
  await expect(row).toContainText("facturation");
  const toggle = page.getByRole("switch", { name: "Activer la tâche Revue du matin" });
  await toggle.click();
  await expect(row).toContainText("arrêtée");
  await expect(toggle).not.toBeChecked();
  await toggle.click();
  await expect(row).toContainText("prochain passage");

  await row.click();
  await page.getByRole("button", { name: "Lancer maintenant" }).click();
  await expect(page.getByText("Terminé", { exact: true })).toBeVisible({ timeout: 40_000 });
  await expect(page.getByText(/^Reçu : Relis les commits/)).toBeVisible();
  await shoot(page, "routines-passages");
  await page.getByRole("button", { name: "Ouvrir la session" }).click();
  await expect(page.getByRole("log", { name: "Conversation" })).toContainText("Relis les commits");

  // Le dossier disparu : le passage échoue et la ligne dit pourquoi.
  await rm(`${stage.vps.home}/projets/facturation`, { recursive: true });
  await nav.getByRole("button", { name: "Tâches programmées" }).click();
  await row.click();
  await page.getByRole("button", { name: "Lancer maintenant" }).click();
  await expect(page.getByText("Échec : le dossier n’existe plus")).toBeVisible();
  await page.getByRole("button", { name: "Toutes les tâches" }).click();
  await expect(row).toBeFocused();
  await expect(row).toContainText("Échec : le dossier n’existe plus");
  await shoot(page, "routines-liste");

  await row.click();
  await page.getByRole("button", { name: "Supprimer" }).click();
  const confirm = page.getByRole("dialog", { name: "Supprimer « Revue du matin » ?" });
  await expect(confirm).toContainText("Les sessions qu’elle a ouvertes");
  await shoot(page, "routines-suppression");
  await confirm.getByRole("button", { name: "Supprimer" }).click();
  await expect(page.getByRole("heading", { name: "Aucune tâche programmée" })).toBeVisible();
});
