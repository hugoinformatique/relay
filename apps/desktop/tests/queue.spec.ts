import { expect, type Page } from "@playwright/test";
import { setup, shoot, test } from "./app";

test.use({ demo: true });

const field = (page: Page) => page.getByRole("textbox", { name: /^Message à/ });
const queue = (page: Page) => page.getByRole("region", { name: "À la suite" });
const row = (page: Page, text: string) =>
  queue(page).getByRole("listitem").filter({ hasText: text });

test("les demandes à la suite partent une à une, et reprennent après la limite", async ({
  page,
  stage,
}) => {
  await setup(page, stage, "done");
  const nav = page.getByRole("navigation", { name: "Navigation" });
  await nav.getByRole("button", { name: "Nouvelle session dans atelier-velo" }).click();
  await page.getByRole("menuitem", { name: "Claude Code" }).click();
  await expect(field(page)).toBeFocused({ timeout: 15_000 });
  const add = page.getByRole("button", { name: "Mettre à la suite" });

  // Au repos, il n'y a rien à attendre : le message part tout de suite.
  const thread = page.getByRole("log", { name: "Conversation" });
  await field(page).fill("relectures");
  await expect(add).toHaveCount(0);
  await field(page).press("Enter");
  await expect(thread).toContainText("sans rien modifier", { timeout: 15_000 });

  // À la limite, la reprise se programme d'un clic et passe devant le reste.
  await field(page).fill("limite");
  await field(page).press("Enter");
  const back = queue(page).getByRole("button", { name: /^Reprendre (demain )?à \d\d:\d\d$/ });
  await expect(back).toBeVisible({ timeout: 15_000 });
  await expect(queue(page)).toContainText("Limite du compte atteinte");
  await shoot(page, "suite-1-limite");
  await back.click();
  await field(page).fill("Puis relance les tests");
  await add.click();
  await expect(queue(page)).toContainText(/Limite atteinte, reprise (demain )?à \d\d:\d\d/);
  await expect(queue(page).getByRole("listitem")).toHaveText([/Reprendre le travail/, /tests/]);
  await expect(nav.getByText("limite +2")).toBeVisible();
  await shoot(page, "suite-2-programmee");

  // Repris à la main plus tôt, le travail n'est pas repris deux fois et la suite s'enchaîne.
  await field(page).fill("bonjour");
  await field(page).press("Enter");
  await expect(thread).toContainText("Reçu : Puis relance les tests", { timeout: 20_000 });
  await expect(thread).not.toContainText("Continue");
  await expect(queue(page)).toHaveCount(0);

  // Pendant le travail, un second bouton met à la suite.
  await expect(page.getByRole("button", { name: "Arrêter", exact: true })).toHaveCount(0);
  await field(page).fill("patience");
  await field(page).press("Enter");
  await expect(field(page)).toHaveValue("");
  await field(page).fill("Relis la page des tarifs");
  await add.click();
  await expect(row(page, "Relis la page des tarifs")).toBeVisible();
  await queue(page).getByRole("button", { name: "Mettre en pause" }).click();
  await expect(queue(page)).toContainText("Suite en pause");
  await field(page).fill("Corrige la page contact, puis vérifie le formulaire sur un petit écran");
  await field(page).press("Control+Enter");
  await field(page).fill("Mets à jour le journal");
  await field(page).press("Control+Enter");
  await expect(queue(page).getByRole("listitem")).toHaveCount(3);
  await expect(nav.getByText("en pause +3")).toBeVisible();
  await row(page, "Corrige").hover();
  await shoot(page, "suite-3-pause");

  // Modifiée, une demande revient dans la saisie ; retirée, elle disparaît.
  await row(page, "Corrige").getByRole("button", { name: "Modifier" }).click();
  await expect(field(page)).toHaveValue(/^Corrige la page contact/);
  await expect(field(page)).toBeFocused();
  await field(page).fill("Corrige la page contact");
  await field(page).press("Control+Enter");
  await row(page, "Mets à jour").hover();
  await row(page, "Mets à jour").getByRole("button", { name: "Retirer de la suite" }).click();
  await expect(queue(page).getByRole("listitem")).toHaveText([/tarifs/, /contact/]);

  // Reprise : l'ordre est gardé, chacune attend la fin de la précédente.
  await queue(page).getByRole("button", { name: "Reprendre" }).click();
  await expect(thread).toContainText("Reçu : Relis la page des tarifs", { timeout: 20_000 });
  await expect(row(page, "contact")).toBeVisible();
  await expect(thread).toContainText("Reçu : Corrige la page contact", { timeout: 20_000 });
  await expect(queue(page)).toHaveCount(0);
});
