import { expect } from "@playwright/test";
import { setup, shoot, test } from "./app";

test.use({ demo: true });

test("services : une panne d'Anthropic se voit sur la session, puis s'explique", async ({
  page,
  stage,
}) => {
  await setup(page, stage, "done");
  const nav = page.getByRole("navigation", { name: "Navigation" });
  const entry = nav.getByRole("button", { name: /^État des services/ });
  await entry.click();
  await expect(
    page.getByRole("heading", { name: "Vos fournisseurs n’annoncent aucune panne" }),
  ).toBeVisible();
  await expect(page.getByText("Fonctionne normalement")).toHaveCount(3);
  await shoot(page, "services-calme");

  await nav.getByRole("button", { name: "Nouvelle session dans atelier-velo" }).click();
  await page
    .getByRole("menuitem", { name: /^Claude Code/ })
    .first()
    .click();
  await expect(page.getByRole("tab", { selected: true })).toBeVisible();

  await stage.incident("incident");
  await entry.click();
  // La lecture précédente est encore fraîche : on la redemande au bout de quelques secondes.
  await page.waitForTimeout(5_500);
  await page.getByRole("button", { name: "Relire maintenant" }).click();
  await expect(page.getByRole("heading", { name: "Anthropic annonce un incident" })).toBeVisible();
  await expect(page.getByText("Message d’Anthropic", { exact: false })).toBeVisible();
  await expect(entry).toContainText("incident");
  await shoot(page, "services-incident");

  await page.getByRole("tab").first().click();
  const banner = page
    .getByRole("status")
    .filter({ hasText: "Anthropic annonce un incident sur Claude Code : panne partielle" });
  await expect(banner).toBeVisible();
  await shoot(page, "services-bandeau");
  await banner.getByRole("button", { name: "Plus tard" }).click();
  await expect(banner).toBeHidden();
});
