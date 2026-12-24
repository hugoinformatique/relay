import { existsSync } from "node:fs";
import { join } from "node:path";
import { expect, type Page } from "@playwright/test";
import { setup, test } from "./app";

test.use({ demo: true });

const SHOTS = process.env.RELAY_SHOTS;

async function shoot(page: Page, name: string) {
  if (!SHOTS) return;
  for (const width of [1180, 760]) {
    await page.setViewportSize({ width, height: 900 });
    for (const colorScheme of ["light", "dark"] as const) {
      await page.emulateMedia({ colorScheme });
      await page.waitForTimeout(350);
      await page.screenshot({ path: `${SHOTS}/${name}-${width}-${colorScheme}.png` });
    }
  }
  await page.emulateMedia({ colorScheme: "light" });
  await page.setViewportSize({ width: 1180, height: 760 });
}

test("skills : découvrir, lire avant d'installer, installer puis retirer", async ({
  page,
  stage,
}) => {
  await setup(page, stage, "done");
  await page.getByRole("button", { name: "Skills" }).click();
  await expect(page.getByRole("heading", { name: "Pour de belles interfaces" })).toBeVisible();
  await shoot(page, "skills");

  // Rien n'est installé avant d'avoir été montré.
  await page.getByRole("button", { name: /^frontend-design/ }).click();
  const sheet = page.getByRole("dialog");
  await expect(sheet.getByText("Licence Apache 2.0")).toBeVisible();
  await sheet.getByText("Lire la skill").click();
  await expect(sheet.getByText("Contenu de démonstration")).toBeVisible();
  await sheet.getByText("Lire la skill").click();
  const installed = join(stage.vps.home, ".claude/skills/frontend-design/SKILL.md");
  expect(existsSync(installed)).toBe(false);
  await shoot(page, "skills-apercu");
  await sheet.getByRole("button", { name: "Installer" }).click();
  await expect(sheet).toHaveCount(0);
  await expect(page.getByText("frontend-design est installée")).toBeVisible();
  expect(existsSync(installed)).toBe(true);

  await page.getByRole("radio", { name: "Installées" }).click();
  const row = page.getByRole("listitem").filter({ hasText: "anthropics/skills" });
  await expect(row).toContainText("frontend-design");
  await shoot(page, "skills-installees");
  await row.getByRole("button", { name: "Retirer" }).click();
  await expect(page.getByText("frontend-design est retirée")).toBeVisible();
  expect(existsSync(installed)).toBe(false);
});

test("skills : une banque se parcourt, une adresse collée s'ouvre, une erreur s'explique", async ({
  page,
  stage,
}) => {
  await setup(page, stage, "done");
  await page.getByRole("button", { name: "Skills" }).click();
  await page.getByRole("button", { name: /^Anthropic / }).click();
  await expect(page.getByRole("heading", { name: "13 skills" })).toBeVisible();
  await shoot(page, "skills-banque");
  await page.getByLabel("Chercher dans cette banque").fill("webapp");
  await page.getByRole("button", { name: /^webapp-testing/ }).click();
  const sheet = page.getByRole("dialog");
  await expect(sheet.getByText("des programmes que l’agent pourra lancer")).toBeVisible();
  await expect(sheet.getByText("autorise d’avance certaines actions")).toBeVisible();
  await shoot(page, "skills-avertissement");
  await page.keyboard.press("Escape");

  await page.getByRole("button", { name: "Toutes les banques" }).click();
  const search = page.getByLabel(/^Chercher une skill/);
  await search.fill("https://github.com/acme/skills/tree/main/devis");
  await search.press("Enter");
  await expect(page.getByRole("button", { name: /^devis/ })).toBeVisible();

  await page.getByRole("button", { name: "Toutes les banques" }).click();
  await search.fill("acme/absent");
  await page.getByRole("button", { name: /^Ouvrir acme\/absent/ }).click();
  await expect(page.getByText("Ce dépôt est introuvable")).toBeVisible();
});
