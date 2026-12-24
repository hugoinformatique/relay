import { expect, type Page } from "@playwright/test";
import { test } from "./app";

const SHOTS = process.env.RELAY_SHOTS;

async function shoot(page: Page, name: string) {
  if (!SHOTS) return;
  for (const colorScheme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme });
    await page.waitForTimeout(350);
    await page.screenshot({ path: `${SHOTS}/${name}-${colorScheme}.png`, fullPage: true });
  }
  await page.emulateMedia({ colorScheme: "light" });
}

test("accueil : trois réponses, trois parcours", async ({ page, stage }) => {
  await page.goto(stage.url);
  await expect(page.getByRole("heading", { name: "Où vivront vos projets ?" })).toBeVisible();
  await shoot(page, "accueil-1-machine");

  await page.getByRole("button", { name: /^Sur une machine à moi/ }).click();
  await expect(page.getByText("hostname -I")).toBeVisible();
  await page.getByRole("radio", { name: "Ailleurs" }).click();
  await expect(page.getByRole("button", { name: "Télécharger Tailscale" })).toBeVisible();
  await shoot(page, "accueil-2-a-moi");
  await page.getByRole("button", { name: "Revenir" }).click();

  // Au clavier, sans souris : une réponse, une description, un conseil.
  await page.getByRole("button", { name: /^Je ne sais pas/ }).press("Enter");
  await page
    .getByLabel("Décrivez vos projets")
    .fill("Un site pour mon atelier, avec des réservations");
  await expect(page.getByRole("checkbox", { name: /base de données/ })).toBeChecked();
  await shoot(page, "accueil-3-besoins");
  await page.getByRole("button", { name: "Voir le conseil" }).click();
  await expect(page.getByRole("heading", { name: "Prenez 8 Go de mémoire" })).toBeVisible();

  // Le jeu enregistré ne laisse du stock OVHcloud qu'à Gravelines.
  const first = page.getByRole("button", { name: /^OVHcloud VPS-2/ });
  await expect(first).toContainText("En stock : Gravelines");
  await expect(first).toContainText("€ par mois");
  await expect(page.getByText("Aucun de ces liens n’est rémunéré")).toBeVisible();
  await shoot(page, "accueil-4-conseil");
  await page.getByRole("button", { name: /^Voir \d+ autres? offres?/ }).click();
  await shoot(page, "accueil-5-offres");

  await page.getByRole("button", { name: "J’ai mon serveur" }).click();
  await expect(page.getByLabel("Adresse du serveur")).toBeFocused();
});
