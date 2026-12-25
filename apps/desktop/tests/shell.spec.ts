import { expect, type Page } from "@playwright/test";
import { expectScreen, setup, test } from "./app";

test.use({ demo: true });

const OUT = process.env.SHOTS;
const newIn = async (page: Page, project: string, kind: string) => {
  const nav = page.getByRole("navigation", { name: "Navigation" });
  await nav.getByRole("button", { name: `Nouvelle session dans ${project}` }).click();
  await page.getByRole("menuitem", { name: kind }).click();
  await expect(page.getByRole("tab", { selected: true })).toBeVisible();
  if (kind !== "Terminal") {
    await page.getByRole("textbox", { name: `Message à ${kind}` }).waitFor();
    await page.keyboard.press("Control+Shift+J");
  }
  await expect(page.locator(".xterm-helper-textarea:focus")).toBeAttached();
};

test("fenêtre principale : sessions, onglets, projets et reprise", async ({ page, stage }) => {
  const shot = async (name: string) => {
    if (!OUT) return;
    await page.waitForTimeout(500);
    for (const colorScheme of ["light", "dark"] as const) {
      await page.emulateMedia({ colorScheme });
      await page.waitForTimeout(150);
      await page.screenshot({ path: `${OUT}/${name}-${colorScheme}.png` });
    }
  };
  await setup(page, stage, "done");
  const nav = page.getByRole("navigation", { name: "Navigation" });
  await expect(nav.getByRole("button", { name: /^atelier-velo/ })).toBeVisible();
  await expect(page.getByText("Aucune session ouverte")).toBeVisible();
  await shot("1-accueil");

  await newIn(page, "atelier-velo", "Claude Code");
  await expectScreen(page, "Démonstration");
  await expect(page.getByRole("tab", { selected: true })).toBeVisible();
  await expect(page.getByRole("complementary")).toContainText("horaires.ts");
  await expect(nav.getByRole("button", { name: /^Créneaux du samedi/ })).toBeVisible();
  await shot("2-session");

  await newIn(page, "facturation", "Terminal");
  await expect(page.getByRole("tab")).toHaveCount(2);
  await page.keyboard.type("echo relay-$((40+2))\n");
  await expectScreen(page, "relay-42");

  // Retour à la première session : le contenu est encore là, sans nouvelle connexion.
  await page.getByRole("tab").first().click();
  await expectScreen(page, "Démonstration");

  await page.keyboard.press("Control+Shift+K");
  await page.keyboard.type("factu");
  await shot("3-palette");
  await page.keyboard.press("Escape");

  await nav.getByRole("button", { name: /^atelier-velo/ }).click();
  await expect(page.getByRole("heading", { level: 1, name: "atelier-velo" })).toBeFocused();
  const history = page.getByRole("list", { name: "Historique des branches" });
  await expect(history.getByText("Page des tarifs")).toBeVisible();
  await expect(history.getByText("entretien-hiver")).toBeVisible();
  await shot("4-projet");

  await nav.getByRole("button", { name: "Réglages" }).click();
  await expect(page.getByText("Appareils autorisés")).toBeVisible();
  await expect(page.getByText("cet appareil")).toBeVisible();
  // La dernière ligne rejoint le contenu au ras de la fenêtre : aucun coin rond ne la coupe.
  await expect(page.locator("[data-shore-sheet]")).toHaveCSS("border-bottom-left-radius", "0px");
  const look = page.getByRole("radiogroup", { name: "Apparence" });
  await look.getByRole("radio", { name: "Sombre" }).click();
  await expect(look.getByRole("radio", { name: "Sombre" })).toBeChecked();
  await shot("5-reglages");

  await page.keyboard.press("Control+Shift+N");
  await expect(page.getByRole("dialog")).toBeVisible();
  await shot("6-nouvelle-session");
  await page.keyboard.press("Escape");

  // L'app se ferme et se rouvre : mêmes onglets, même contenu.
  await page.reload();
  await expect(page.getByRole("tab")).toHaveCount(2);
  await page.getByRole("tab").nth(1).click();
  await expectScreen(page, "relay-42");

  // Terminer la session referme son onglet.
  await nav
    .getByRole("button", { name: /^Actions de la session/ })
    .last()
    .click();
  await page.getByRole("menuitem", { name: "Terminer la session" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Terminer la session" }).click();
  await expect(page.getByRole("tab")).toHaveCount(1);
});

test("créer un projet, puis en cloner un", async ({ page, stage }) => {
  await setup(page, stage, "done");
  await page.getByRole("button", { name: "Ajouter un projet" }).first().click();
  const dialog = page.getByRole("dialog");
  await dialog.getByText("Nouveau dossier").click();
  await dialog.getByRole("button", { name: "Créer le dossier" }).click();
  await expect(dialog.getByRole("alert")).toHaveText("Donnez un nom au dossier");
  await dialog.getByLabel("Nom du dossier").fill("essai");
  await dialog.getByRole("button", { name: "Créer le dossier" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "essai" })).toBeVisible();
  await expect(page.getByText("pas suivi par Git")).toBeVisible();

  await page.getByRole("button", { name: "Ajouter un projet" }).first().click();
  await dialog.getByLabel("Adresse du dépôt").fill("https://127.0.0.1:9/exemple/perdu.git");
  await dialog.getByRole("button", { name: "Cloner le dépôt" }).click();
  await expect(dialog.getByText("Le clonage a échoué")).toBeVisible();
});

test("coupure puis reprise", async ({ page, stage }) => {
  await setup(page, stage, "done");
  await newIn(page, "facturation", "Terminal");
  await page.keyboard.type("echo avant-$((1+1))\n");
  await expectScreen(page, "avant-2");
  await stage.incident("kill-agent");
  await expect(page.getByText("Serveur hors ligne")).toBeVisible();
  if (OUT) await page.screenshot({ path: `${OUT}/7-hors-ligne.png` });
  await stage.incident("start-agent");
  await expect(page.getByText("Serveur hors ligne")).toBeHidden({ timeout: 40_000 });
  await page.keyboard.type("echo apres-$((2+2))\n");
  await expectScreen(page, "apres-4");
  await expectScreen(page, "avant-2");
});
