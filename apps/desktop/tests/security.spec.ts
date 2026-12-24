import { expect, type Page } from "@playwright/test";
import { readFileSync, writeFileSync } from "node:fs";
import { expectScreen, setup, test } from "./app";

const SHOTS = process.env.SHOTS;

async function shot(page: Page, name: string) {
  if (!SHOTS) return;
  for (const colorScheme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme });
    await page.waitForTimeout(400);
    await page.screenshot({ path: `${SHOTS}/${name}-${colorScheme}.png` });
  }
  await page.emulateMedia({ colorScheme: "light" });
}

const row = (page: Page, name: string) => page.getByRole("listitem").filter({ hasText: name });

async function password(page: Page, value: string) {
  await expectScreen(page, "Mot de passe de demo");
  await page.keyboard.type(value);
  await page.keyboard.press("Enter");
}

test.describe("serveur que l'on administre", () => {
  test.use({ admin: true });

  test("le serveur est protégé pendant l'onboarding, puis relu dans les réglages", async ({
    page,
    stage,
  }) => {
    test.setTimeout(120_000);
    await setup(page, stage, "secure");
    await expect(page.getByLabel("Les mots de passe sont acceptés")).toBeChecked();
    // Un site reste ouvert, une base de données se ferme sauf avis contraire.
    await expect(page.getByLabel("443")).toBeChecked();
    await expect(page.getByLabel("51820 UDP")).toBeChecked();
    await expect(page.getByLabel("5432")).not.toBeChecked();
    await expect(page.getByText("Gardez un second accès")).toBeVisible();
    await shot(page, "etape");

    await page.getByRole("button", { name: "Protéger le serveur" }).click();
    await expectScreen(page, "Mot de passe de demo");
    await shot(page, "mot-de-passe");
    await password(page, "secret");
    const dialog = page.getByRole("dialog");
    await expect(dialog.getByRole("heading")).toHaveText("Les réglages sont en place", {
      timeout: 30_000,
    });
    await shot(page, "termine");
    // L'écran derrière la fenêtre est déjà à jour quand elle se ferme.
    await expect(page.getByText("SSH refuse les mots de passe")).toBeAttached();
    await dialog.getByRole("button", { name: "Fermer" }).click();

    await expect(row(page, "Connexion par clé")).toContainText("SSH refuse les mots de passe");
    await expect(row(page, "Pare-feu")).toContainText("Actif, avec ufw");
    await expect(row(page, "Bannissement")).toContainText("Actif, avec fail2ban");
    await expect(page.getByRole("button", { name: "Protéger le serveur" })).toBeHidden();
    await shot(page, "protege");
    const rules = readFileSync(`${stage.vps.home}/.machine/etc/ufw/user.rules`, "utf8");
    expect(rules).toContain("allow 443/tcp");
    expect(rules).not.toContain("5432");

    await page.getByRole("button", { name: "Continuer", exact: true }).click();
    await page.getByRole("button", { name: /^(Passer cette étape|Continuer)$/ }).click();
    await page.getByRole("button", { name: "Lancer la vérification" }).click();
    await page.getByRole("button", { name: "Ouvrir Relay" }).click();
    await page.getByRole("button", { name: "Réglages" }).click();
    await expect(row(page, "Pare-feu")).toContainText("Actif, avec ufw");
    await row(page, "Pare-feu").scrollIntoViewIfNeeded();
    await shot(page, "reglages");
  });

  test("sans nouvelle connexion possible, le serveur revient en arrière", async ({
    page,
    stage,
  }) => {
    test.setTimeout(120_000);
    await setup(page, stage, "secure");
    writeFileSync(`${stage.vps.home}/.machine/delai`, "6");
    await page.getByRole("button", { name: "Protéger le serveur" }).click();
    await expectScreen(page, "Mot de passe de demo");
    // La clé de l'app n'ouvre plus : la preuve attendue est impossible.
    writeFileSync(`${stage.vps.home}/.ssh/authorized_keys`, "");
    await password(page, "secret");
    const dialog = page.getByRole("dialog");
    await expect(dialog.getByRole("heading")).toHaveText("Relay vérifie votre accès", {
      timeout: 30_000,
    });
    await shot(page, "verification");
    await expect(dialog.getByRole("heading")).toHaveText("Le serveur est revenu en arrière", {
      timeout: 30_000,
    });
    await dialog.getByRole("button", { name: "Fermer" }).click();
    await expect(page.getByLabel("Les mots de passe sont acceptés")).toBeVisible();
    await expect(row(page, "Pare-feu")).toContainText("Aucun sur ce serveur");
    await expect(page.getByText("votre accès est intact")).toBeVisible();
    await shot(page, "revenu");
  });
});

test("ailleurs que sur Debian et Ubuntu, le bilan s'affiche sans bouton", async ({
  page,
  stage,
}) => {
  await setup(page, stage, "secure");
  await expect(page.getByText("À régler vous-même sur ce serveur")).toBeVisible();
  await expect(page.getByRole("checkbox")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Protéger le serveur" })).toBeHidden();
  await shot(page, "bilan");
});
