import { expect, type Page } from "@playwright/test";
import { readFile } from "node:fs/promises";
import { core, setup, shoot, test, type Stage } from "./app";

test.use({ demo: true });

const field = (page: Page) => page.getByRole("textbox", { name: "Message à Claude Code" });
const thread = (page: Page) => page.getByRole("log", { name: "Conversation" });
const hours = (stage: Stage) =>
  readFile(`${stage.vps.home}/projets/atelier-velo/src/horaires.ts`, "utf8");

/** Le tour est fini pour l'agent, pas seulement à l'écran : un retour serait refusé avant. */
async function idle(page: Page) {
  const state = (await core(page, "state", {})) as { servers: { id: string }[] };
  const server = state.servers[0]?.id;
  await expect
    .poll(async () => {
      const sessions = (await core(page, "api", {
        server,
        method: "GET",
        path: "/v1/sessions",
      })) as { working: boolean | null }[];
      return sessions.some(({ working }) => working);
    })
    .toBe(false);
}

async function start(page: Page) {
  const nav = page.getByRole("navigation", { name: "Navigation" });
  await nav.getByRole("button", { name: "Nouvelle session dans atelier-velo" }).click();
  await page.getByRole("menuitem", { name: "Claude Code" }).click();
  await expect(field(page)).toBeFocused({ timeout: 15_000 });
  // La démonstration laisse un sous-agent au travail, ce qui interdit tout retour : il rend d'abord.
  await field(page).fill("relectures");
  await field(page).press("Enter");
  await expect(thread(page)).toContainText("Reçu : relectures");
  await idle(page);
}

test("points : revenir avant une demande, puis annuler le retour, sur le disque", async ({
  page,
  stage,
}) => {
  await setup(page, stage, "done");
  await start(page);
  const before = await hours(stage);
  await field(page).fill("écriture");
  await field(page).press("Enter");
  await expect(thread(page)).toContainText("J'ai ajouté le dimanche aux horaires.");
  const after = await hours(stage);
  expect(after).not.toBe(before);
  await idle(page);

  await field(page).fill("Mon brouillon");
  // Au clavier : l'action est hors de vue mais dans l'ordre, et se montre quand elle a le focus.
  const buttons = page.getByRole("button", { name: "Revenir avant cette demande" });
  const back = buttons.last();
  await expect(buttons).toHaveCount(2);
  await back.focus();
  await expect(back).toHaveCSS("opacity", "1");
  await shoot(page, "points-demande");
  await back.press("Enter");

  const dialog = page.getByRole("dialog", { name: "Revenir avant cette demande" });
  await expect(dialog.getByRole("heading", { name: "1 fichier changera" })).toBeVisible();
  await expect(dialog).toContainText("src/horaires.ts");
  await expect(dialog).toContainText("export const dimanche = [];");
  await expect(dialog).toContainText("La conversation, elle, ne recule pas");
  await shoot(page, "points-apercu");
  expect(await hours(stage)).toBe(after);
  await dialog.getByRole("button", { name: "Revenir à cet état" }).click();

  const done = page.getByRole("dialog", { name: "Retour en arrière" });
  await expect(done).toContainText("1 fichier est revenu à l’état d’avant.");
  expect(await hours(stage)).toBe(before);
  // La fenêtre masque la saisie aux lecteurs d'écran : on la désigne autrement.
  const draft = page.locator('textarea[aria-label="Message à Claude Code"]');
  await expect(draft).toHaveValue(
    "Mon brouillon\n\nLes fichiers sont revenus à l’état d’avant : src/horaires.ts. Relis-les avant de continuer.",
  );
  await shoot(page, "points-fait");

  await done.getByRole("button", { name: "Annuler ce retour" }).click();
  await expect(done).toContainText("Le retour est annulé");
  expect(await hours(stage)).toBe(after);
  await expect(draft).toHaveValue("Mon brouillon");
  await page.keyboard.press("Escape");
  await expect(done).toHaveCount(0);
  // Après trois écrans, le focus revient à la demande d'où la fenêtre est sortie.
  await expect(back).toBeFocused();
  // Rien n'a été envoyé à la place de l'utilisateur.
  await expect(thread(page)).not.toContainText("Les fichiers sont revenus");

  // Depuis le menu de la session : la liste, l'heure à gauche et la demande à droite.
  const nav = page.getByRole("navigation", { name: "Navigation" });
  await nav.getByRole("button", { name: /^Actions de la session/ }).click();
  await page.getByRole("menuitem", { name: "Retour en arrière" }).click();
  const list = page.getByRole("dialog", { name: "Retour en arrière" });
  await expect(list.getByRole("button", { name: /Avant un retour en arrière/ })).toHaveCount(2);
  await expect(list.getByRole("button", { name: /écriture/ })).toBeVisible();
  await shoot(page, "points-liste");
  // D'une étape à l'autre, la fenêtre reste en place : elle ne se referme ni ne se rouvre.
  const seen = await list.getByRole("button", { name: /écriture/ }).evaluate(async (button) => {
    (button as HTMLElement).click();
    await new Promise((next) => requestAnimationFrame(() => requestAnimationFrame(next)));
    const shown = document.querySelector("[role=dialog]");
    return shown && getComputedStyle(shown).opacity;
  });
  expect(seen).toBe("1");
  await expect(page.getByRole("dialog", { name: "Revenir avant cette demande" })).toContainText(
    "1 fichier changera",
  );
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(nav.getByRole("button", { name: /^Actions de la session/ })).toBeFocused();
});

test("points : une session au travail refuse le retour, sans toucher aux fichiers", async ({
  page,
  stage,
}) => {
  await setup(page, stage, "done");
  await start(page);
  await field(page).fill("écriture");
  await field(page).press("Enter");
  await expect(thread(page)).toContainText("J'ai ajouté le dimanche aux horaires.");
  const after = await hours(stage);
  await field(page).fill("patience");
  await field(page).press("Enter");
  await expect(thread(page)).toContainText("travaille");

  await page.getByRole("button", { name: "Revenir avant cette demande" }).nth(1).click();
  const dialog = page.getByRole("dialog", { name: "Revenir avant cette demande" });
  // La ligne ajoutée depuis se lit sans la couleur.
  await expect(dialog.locator('pre [data-sign="-"] b').first()).toHaveText("−");
  await dialog.getByRole("button", { name: "Revenir à cet état" }).click();
  await expect(dialog.getByRole("alert")).toContainText("Une session travaille dans ce dossier");
  await expect(dialog.getByRole("button", { name: "Réessayer" })).toBeEnabled();
  await shoot(page, "points-refus");
  expect(await hours(stage)).toBe(after);
});
