import { expect, type Locator, type Page } from "@playwright/test";
import { expectScreen, setup, test } from "./app";

// Défauts trouvés en relecture : noms longs, sorties larges, focus perdu, fenêtre étroite.
test.use({ demo: true });

const OUT = process.env.SHOTS;
const TYPING = ".xterm-helper-textarea:focus";
const shot = async (page: Page, name: string) => {
  if (!OUT) return;
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${OUT}/${name}.png` });
};
const inside = async (page: Page, target: Locator) => {
  const box = await target.boundingBox();
  const { width, height } = page.viewportSize() ?? { width: 0, height: 0 };
  expect(box && box.x >= 0 && box.x + box.width <= width && box.y + box.height <= height).toBe(
    true,
  );
};
const open = async (page: Page) => {
  await page.keyboard.press("Control+Shift+T");
};

test("un clonage refusé laisse la fenêtre utilisable, un nom long aussi", async ({
  page,
  stage,
}) => {
  await page.setViewportSize({ width: 820, height: 600 });
  await setup(page, stage, "done");
  const add = page.getByRole("button", { name: "Ajouter un projet" }).first();
  const dialog = page.getByRole("dialog");
  await add.click();
  await dialog
    .getByLabel("Adresse du dépôt")
    .fill(`https://127.0.0.1:9/${"tres-long-dossier-".repeat(6)}/perdu.git`);
  const clone = dialog.getByRole("button", { name: "Cloner le dépôt" });
  await clone.click();
  await expect(dialog.getByText("Le clonage a échoué")).toBeVisible();
  await inside(page, clone);
  expect(await dialog.evaluate((element) => element.scrollWidth - element.clientWidth)).toBe(0);
  await shot(page, "s1-clonage");
  await page.keyboard.press("Escape");
  await expect(add).toBeFocused();

  await add.click();
  await dialog.getByText("Nouveau dossier").click();
  const name = `refonte-du-site-${"tres-long-".repeat(8)}fin`;
  await dialog.getByLabel("Nom du dossier").fill(name);
  await dialog.getByRole("button", { name: "Créer le dossier" }).click();
  await expect(page.getByRole("heading", { level: 1, name })).toBeVisible();
  await inside(page, page.getByRole("main").getByRole("button", { name: "Nouvelle session" }));
  await shot(page, "s2-nom-long");
});

test("le focus revient au terminal, puis à l'accueil", async ({ page, stage }) => {
  await setup(page, stage, "done");
  await open(page);
  await expect(page.locator(TYPING)).toBeAttached();
  for (const key of ["K", "N"]) {
    await page.keyboard.press(`Control+Shift+${key}`);
    await expect(page.getByRole("dialog")).toBeVisible();
    await expect(page.locator(TYPING)).not.toBeAttached();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("dialog")).toBeHidden();
    await expect(page.locator(TYPING)).toBeAttached();
  }
  await page.keyboard.press("Control+Shift+W");
  await expect(page.getByRole("tab")).toHaveCount(0);
  await expect(
    page.getByRole("main").getByRole("button", { name: "Nouvelle session" }),
  ).toBeFocused();
});

test("neuf onglets dans une fenêtre étroite, puis hors ligne", async ({ page, stage }) => {
  await page.setViewportSize({ width: 820, height: 600 });
  await setup(page, stage, "done");
  const tabs = page.getByRole("tab");
  for (let count = 1; count <= 9; count += 1) {
    await open(page);
    await expect(tabs).toHaveCount(count);
    // Deux raccourcis identiques à moins de 120 ms comptent pour un seul.
    await page.waitForTimeout(150);
  }
  const selected = page.getByRole("tab", { selected: true });
  expect((await selected.boundingBox())?.width).toBeGreaterThan(100);
  await inside(page, selected);
  await shot(page, "s3-onglets");

  await stage.incident("kill-agent");
  await expect(page.getByText("Serveur hors ligne")).toBeVisible();
  const strip = page.getByText("Reconnexion en cours").locator("visible=true");
  expect((await strip.boundingBox())?.height).toBeLessThan(48);
  await shot(page, "s4-hors-ligne");
  await page.keyboard.press("Control+Shift+N");
  await expect(page.getByRole("button", { name: "Ouvrir la session" })).toBeDisabled();
  await expect(page.getByText("Une session s’ouvrira dès son retour")).toBeVisible();
  await stage.incident("start-agent");
  await expect(page.getByRole("button", { name: "Ouvrir la session" })).toBeEnabled({
    timeout: 30_000,
  });
});

test("ouvrir une session ne déplace pas les projets", async ({ page, stage }) => {
  await setup(page, stage, "done");
  const nav = page.getByRole("navigation", { name: "Navigation" });
  const names = () =>
    nav
      .getByRole("button", { name: /^Nouvelle session dans/ })
      .evaluateAll((buttons) => buttons.map((button) => button.getAttribute("aria-label")));
  await expect(nav.getByRole("button", { name: /^atelier-velo/ })).toBeVisible();
  const before = await names();
  expect(before.length).toBeGreaterThan(1);
  await nav.getByRole("button", { name: before.at(-1) ?? "" }).click();
  await page.getByRole("menuitem", { name: "Terminal" }).click();
  await expect(page.getByRole("tab")).toHaveCount(1);
  expect(await names()).toEqual(before);
});

test("un collage piégé ne lance rien", async ({ page, stage }) => {
  await setup(page, stage, "done");
  await open(page);
  await expect(page.locator(TYPING)).toBeAttached();
  await page.keyboard.type("echo pret-$((1+1))\n");
  await expectScreen(page, "pret-2");
  await page.locator(TYPING).evaluate((field) => {
    const data = new DataTransfer();
    data.setData("text/plain", "echo colle\u001b[201~\recho pirate-$((40+2))\r");
    field.dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true }));
  });
  await expectScreen(page, "echo pirate-$((40+2))");
  await page.waitForTimeout(500);
  await expect(expectScreen(page, "pirate-42", 500)).rejects.toThrow();
});
