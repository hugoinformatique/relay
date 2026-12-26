import { expect } from "@playwright/test";
import { core, setup, test } from "./app";

const SHOTS = process.env.SHOTS;
const NOTES = {
  version: "9.0.0",
  date: "2027-01-05",
  title: "Une version annoncée avant d’être installée",
  items: [{ kind: "new", on: ["mac"], title: "Essayer demain", body: "Pas encore là." }],
};

test.describe("nouveautés", () => {
  test.use({ update: "9.0.0", notes: JSON.stringify(NOTES) });

  test("ouvertes une fois après une mise à jour, relues à la demande", async ({ page, stage }) => {
    await setup(page, stage, "done");
    const dialog = page.getByRole("dialog", { name: /Quoi de neuf/ });
    // Première installation : rien.
    await expect(page.getByRole("button", { name: "Réglages" })).toBeVisible();
    await expect(dialog).toBeHidden();

    await page.getByRole("button", { name: "Voir ce qui change" }).click();
    await expect(dialog).toContainText(NOTES.title);
    await expect(dialog.getByRole("button", { name: /^Essayer :/ })).toHaveCount(0);
    await page.keyboard.press("Escape");
    await expect(page.getByRole("button", { name: "Voir ce qui change" })).toBeFocused();

    // Comme au premier lancement d'une version plus récente que la dernière vue.
    await core(page, "news_seen", { version: "0.2.1" });
    await page.reload();
    await expect(dialog).toContainText("Montrez des images");
    await expect(dialog.getByRole("button", { name: "Continuer" })).toBeFocused();
    await expect(dialog.getByText("Version 0.3.0")).toBeVisible();
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/nouveautes.png` });
    await page.keyboard.press("Enter");
    await expect(dialog).toBeHidden();
    await page.reload();
    await expect(page.getByRole("button", { name: "Réglages" })).toBeVisible();
    await expect(dialog).toBeHidden();

    await page.getByRole("button", { name: "Réglages" }).click();
    await page.getByRole("button", { name: "Nouveautés" }).click();
    await dialog.getByRole("button", { name: "Essayer : Donner une copie à chaque agent" }).click();
    await expect(page.getByRole("dialog", { name: "Nouvelle session" })).toBeVisible();
  });
});
