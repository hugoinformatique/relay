import { expect } from "@playwright/test";
import { expectScreen, setup, test } from "./app";

const SHOTS = process.env.SHOTS;

test("l'agent se met à jour depuis l'app sans couper la session", async ({ page, stage }) => {
  await setup(page, stage, "done");
  await page.getByRole("button", { name: "Nouvelle session" }).first().click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("radio", { name: "Terminal", exact: true }).click();
  await dialog.getByRole("button", { name: "Ouvrir la session" }).click();
  await expect(page.locator(".xterm-helper-textarea:focus")).toBeAttached();
  await page.keyboard.type("echo avant-$((1+1))\n");
  await expectScreen(page, "avant-2");

  await stage.incident("new-agent");
  await page.reload();
  const banner = page.getByText("Une version plus récente de l’agent est prête");
  await expect(banner).toBeVisible();
  await page.getByRole("button", { name: "Mettre à jour l’agent" }).click();
  await expect(banner).toBeHidden({ timeout: 40_000 });
  await page.keyboard.press("Control+Shift+,");
  await page.getByRole("tab").first().click();
  await expect(page.locator(".xterm-helper-textarea:focus")).toBeAttached();
  await page.keyboard.type("echo apres-$((2+2))\n");
  await expectScreen(page, "apres-4", 30_000);
  await expectScreen(page, "avant-2");
});

test.describe("nouvelle version de l'app", () => {
  test.use({ update: "0.2.0" });
  test("petite fenêtre au démarrage, reportable, puis installée d'elle-même", async ({
    page,
    stage,
  }) => {
    await setup(page, stage, "done");
    const card = page.getByRole("status", { name: "Nouvelle mise à jour disponible" });
    await expect(card).toContainText("Relay 0.2.0 s’installe puis se relance");
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/maj-1.png` });
    await card.getByRole("button", { name: "Plus tard" }).click();
    await expect(card).toBeHidden();

    await page.getByRole("button", { name: "Réglages" }).click();
    await expect(page.getByText("Nouvelle mise à jour disponible : 0.2.0")).toBeVisible();
    // Choisi : elle s'installe sans rien couper, et attend le prochain lancement.
    const auto = page.getByRole("checkbox", { name: "Installer les mises à jour automatiquement" });
    await auto.click();
    await expect(auto).toBeChecked();
    await expect(page.getByText("Relay 0.2.0 s’ouvrira au prochain lancement")).toBeVisible();
    await auto.scrollIntoViewIfNeeded();
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/maj-2.png` });
    // Les réglages le disent déjà : la petite fenêtre attend qu'on en sorte.
    await expect(card).toBeHidden();
    await page.getByRole("button", { name: "Consommation", exact: true }).click();
    await expect(card).toContainText("Mise à jour installée");

    // Au lancement suivant, plus aucune question avant que tout soit prêt.
    await page.reload();
    await expect(card).toContainText("Relay 0.2.0 s’ouvrira au prochain lancement");
  });
});
