import { expect, type Page } from "@playwright/test";
import { setup, test } from "./app";

test.use({ demo: true });

const OUT = process.env.PANEL_SHOTS;

/** Le panneau tel qu'il s'ouvre : 400 sur 580, en clair puis en sombre. */
async function shot(page: Page, name: string): Promise<void> {
  if (!OUT) return;
  for (const colorScheme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme });
    await page.waitForTimeout(350);
    await page.screenshot({ path: `${OUT}/panneau-${name}-${colorScheme}.png` });
  }
  await page.emulateMedia({ colorScheme: "light" });
}

test("depuis le panneau : répondre, écrire dans une conversation, créer une demande", async ({
  page,
  stage,
}) => {
  await setup(page, stage, "done");
  const panel = `${stage.url}/?window=panel`;

  await page.setViewportSize({ width: 400, height: 580 });
  await page.goto(panel);
  const main = page.getByRole("main", { name: "Relay, barre de menus" });
  await expect(main.getByText("Aucune session")).toBeVisible();
  await shot(page, "1-vide");

  // Une autorisation attend, ouverte depuis la grande fenêtre.
  await page.setViewportSize({ width: 1180, height: 760 });
  await page.goto(stage.url);
  const nav = page.getByRole("navigation", { name: "Navigation" });
  await nav.getByRole("button", { name: "Nouvelle session dans facturation" }).click();
  await page.getByRole("menuitem", { name: "Claude Code" }).click();
  const field = page.getByRole("textbox", { name: "Message à Claude Code" });
  await field.fill("autorisation");
  await field.press("Enter");
  await expect(page.getByRole("button", { name: /Autoriser/ }).first()).toBeVisible();

  await page.setViewportSize({ width: 400, height: 580 });
  await page.goto(panel);
  const asked = main.getByRole("region", { name: "À répondre" });
  await expect(asked.getByRole("button", { name: "Refuser" })).toBeVisible();
  await shot(page, "2-a-repondre");
  // Rien de la demande ne se cache au-delà d'un bord : ni en largeur, ni en hauteur.
  const hidden = await asked
    .locator("pre")
    .evaluateAll((blocks) =>
      blocks.filter(
        (block) => block.scrollWidth > block.clientWidth || block.scrollHeight > block.clientHeight,
      ),
    );
  expect(hidden).toHaveLength(0);

  // Répondre sans entrer : la demande quitte l'accueil.
  await asked.getByRole("button", { name: /^Autoriser$/ }).click();
  await expect(asked).toHaveCount(0, { timeout: 20_000 });

  // Une demande nouvelle : projet, outil, texte, envoyer.
  await main.getByRole("button", { name: "Nouvelle demande" }).click();
  await main.getByLabel("Projet").selectOption({ label: "facturation" });
  await main.getByRole("textbox", { name: "Votre demande" }).fill("question");
  await shot(page, "3-nouvelle");
  await main.getByRole("textbox", { name: "Votre demande" }).press("Enter");
  await expect(
    main.getByRole("heading", { name: "Quels créneaux proposer le samedi ?" }),
  ).toBeVisible({ timeout: 30_000 });
  await shot(page, "4-question-conversation");

  // ⌘[ revient, la question est aussi sur l'accueil ; Échap n'y répond pas.
  await page.keyboard.press("Control+BracketLeft");
  await expect(
    asked.getByRole("heading", { name: "Quels créneaux proposer le samedi ?" }),
  ).toBeVisible();
  await shot(page, "5-question-accueil");
  await asked.getByRole("button", { name: "Ne pas répondre" }).click();
  await expect(asked).toHaveCount(0, { timeout: 20_000 });

  // Écrire dans une conversation : le clavier est déjà dans la saisie.
  await main.locator("[data-row]").first().click();
  const reply = main.getByRole("textbox", { name: "Message à Claude Code" });
  await expect(reply).toBeFocused();
  await reply.fill("Que reste-t-il à faire ?");
  await reply.press("Enter");
  await expect(main.getByRole("log", { name: "Conversation" })).toContainText(
    "Que reste-t-il à faire ?",
    { timeout: 20_000 },
  );
  await page.waitForTimeout(1500);
  await shot(page, "6-conversation");
  await page.keyboard.press("Escape");
  await expect(main.getByRole("button", { name: "Nouvelle demande" })).toBeVisible();
  await shot(page, "7-accueil-charge");
});
