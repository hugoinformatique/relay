import { expect, type Page } from "@playwright/test";
import { expectScreen, setup, test } from "./app";

test.use({ demo: true });

const OUT = process.env.SHOTS;
const shot = async (page: Page, name: string) => {
  if (!OUT) return;
  for (const colorScheme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme });
    await page.waitForTimeout(500);
    await page.screenshot({ path: `${OUT}/chat-${name}-${colorScheme}.png` });
  }
};
const field = (page: Page) => page.getByRole("textbox", { name: "Message à Claude Code" });
const thread = (page: Page) => page.getByRole("log", { name: "Conversation" });
const say = async (page: Page, text: string) => {
  await field(page).fill(text);
  await field(page).press("Enter");
};
const start = async (page: Page, project: string) => {
  const nav = page.getByRole("navigation", { name: "Navigation" });
  await nav.getByRole("button", { name: `Nouvelle session dans ${project}` }).click();
  await page.getByRole("menuitem", { name: "Claude Code" }).click();
  await expect(field(page)).toBeFocused({ timeout: 15_000 });
};

test("une conversation se lit, se poursuit et se retrouve au terminal", async ({ page, stage }) => {
  await setup(page, stage, "done");
  await start(page, "atelier-velo");
  const log = thread(page);
  await expect(log).toContainText("Ajoute les créneaux du samedi");
  await expect(log).toContainText("12 tests");
  await shot(page, "1-fil");

  // Les étapes se déplient jusqu'à la modification.
  await log
    .getByRole("button", { name: /étapes/ })
    .first()
    .click();
  await log.getByRole("button", { name: /Modification.*horaires\.ts/ }).click();
  await expect(log).toContainText('export const samedi = ["9h", "12h"];');
  await shot(page, "2-etapes");

  // Un sous-agent s'ouvre à la place du fil, puis on en revient.
  await log.getByRole("button", { name: "Voir la conversation de Relire les horaires" }).click();
  await expect(page.getByRole("region", { name: /Relire les horaires/ })).toContainText(
    "Les horaires affichés correspondent au fichier.",
  );
  await shot(page, "3-sous-agent");
  await page.getByRole("button", { name: "Revenir à la conversation" }).click();
  await expect(field(page)).toBeFocused();

  await say(page, "Bonjour\nsur deux lignes");
  await expect(log).toContainText("Reçu : Bonjour");
  await expect(log).toContainText("sans rien modifier pour l'instant.", { timeout: 15_000 });
  const mine = log.locator("div", { hasText: /^Vous : Bonjour\s+sur deux lignes$/ });
  await expect(mine).toHaveCount(1);

  // La même session, au terminal.
  await page.keyboard.press("Control+Shift+J");
  await expectScreen(page, "Reçu : Bonjour");
  await page.getByRole("radio", { name: "Mode chat" }).click();
  await expect(field(page)).toBeFocused();

  // Les commandes de l'outil, proposées puis envoyées.
  await page.keyboard.type("/cont");
  await expect(page.getByRole("option", { name: /context/ })).toBeVisible();
  await shot(page, "4-commandes");
  await page.keyboard.press("Enter");
  await expect(log).toContainText("15 100 jetons");

  // Un brouillon et la conversation survivent à la fermeture de l'app.
  await page.reload();
  await expect(thread(page)).toContainText("15 100 jetons");
});

test("questions, autorisation et plan se règlent dans le chat ou au terminal", async ({
  page,
  stage,
}) => {
  await setup(page, stage, "done");
  await start(page, "facturation");
  const log = thread(page);
  const nav = page.getByRole("navigation", { name: "Navigation" });

  await say(page, "question");
  const first = page.getByRole("group", { name: "Quels créneaux proposer le samedi ?" });
  await expect(first).toBeVisible();
  await expect(nav.getByText("à répondre")).toBeVisible();
  await shot(page, "5-question");
  await page.waitForTimeout(500);
  await page.keyboard.press("2");
  await page.keyboard.press("Enter");
  const second = page.getByRole("group", { name: "Quelles prestations réserver en ligne ?" });
  await second.getByRole("checkbox", { name: /Révision/ }).click();
  await second.getByRole("checkbox", { name: /Freins/ }).click();
  await shot(page, "6-choix-multiple");
  await page.getByRole("button", { name: "Envoyer la réponse" }).click();
  await expect(log).toContainText("C'est noté : 9h à 13h ; Révision, Freins.", { timeout: 15_000 });
  await expect(nav.getByText("à répondre")).toBeHidden();

  await say(page, "autorisation");
  const approval = page.getByRole("group", { name: "Appliquer cette modification ?" });
  await expect(approval).toContainText("Créneau du samedi");
  await shot(page, "7-autorisation");
  await approval.getByRole("button", { name: /Refuser/ }).click();
  await approval.getByRole("textbox").fill("Plutôt une liste");
  await page.keyboard.press("Enter");
  await expect(log).toContainText("je ne modifie pas le formulaire", { timeout: 15_000 });

  // Réglée au terminal, la demande quitte aussi le chat.
  await say(page, "plan");
  const plan = page.getByRole("group", { name: "Plan proposé" });
  await expect(plan).toContainText("Vérifier avec les tests");
  await shot(page, "8-plan");
  await page.keyboard.press("Control+Shift+J");
  await expect(page.locator(".xterm-helper-textarea:focus")).toBeAttached();
  await expectScreen(page, "3. Non, continuer à préparer");
  await page.keyboard.press("1");
  await page.keyboard.press("Control+Shift+J");
  await expect(plan).toBeHidden();
  await expect(log).toContainText("Le plan est approuvé", { timeout: 15_000 });

  // Arrêter rend la main tout de suite.
  await say(page, "raconte ".repeat(60));
  await page.getByRole("button", { name: "Arrêter" }).click();
  await expect(log).toContainText("Arrêté à votre demande", { timeout: 15_000 });
  await expect(page.getByRole("button", { name: "Arrêter" })).toBeHidden();
});

test("une conversation longue propose d'être résumée", async ({ page, stage }) => {
  await setup(page, stage, "done");
  await start(page, "atelier-velo");
  const log = thread(page);
  await say(page, "longue");
  await expect(log).toContainText("beaucoup parlé", { timeout: 15_000 });
  // L'agent relit les journaux chaque minute, ou à la demande après dix secondes.
  const weight = page.getByRole("button", { name: /tokens par message/ });
  await expect(async () => {
    await page.reload();
    await expect(weight).toContainText("212", { timeout: 4_000 });
  }).toPass({ timeout: 40_000 });
  await shot(page, "9-poids");
  await weight.click();
  await expect(page.getByRole("button", { name: /^Repartir à neuf/ })).toBeVisible();
  await shot(page, "9-poids-ouvert");
  await page.getByRole("button", { name: /^Résumer et continuer/ }).click();
  await expect(log).toContainText("Conversation résumée pour libérer du contexte", {
    timeout: 15_000,
  });
  await expect(weight).toBeHidden();
});

test("un outil quitté au terminal ferme le chat, et la conversation se rouvre", async ({
  page,
  stage,
}) => {
  await setup(page, stage, "done");
  await start(page, "atelier-velo");
  const log = thread(page);
  await say(page, "Bonjour");
  await expect(log).toContainText("sans rien modifier pour l'instant.", { timeout: 15_000 });

  await page.keyboard.press("Control+Shift+J");
  await expectScreen(page, "Reçu : Bonjour");
  await page.keyboard.press("Control+c");
  await expectScreen(page, "atelier-velo$");
  await page.getByRole("radio", { name: "Mode chat" }).click();
  await expect(page.getByText("Claude Code est fermé")).toBeVisible();
  await expect(field(page)).toHaveCount(0);
  await expect(log).toContainText("Reçu : Bonjour");
  await shot(page, "8-ferme");

  await page.getByRole("button", { name: "Rouvrir" }).click();
  await expect(field(page)).toBeVisible({ timeout: 15_000 });
  await say(page, "Encore");
  await expect(log).toContainText("Reçu : Encore", { timeout: 15_000 });
  await page.keyboard.press("Control+Shift+J");
  await expectScreen(page, "Reçu : Encore");
});
