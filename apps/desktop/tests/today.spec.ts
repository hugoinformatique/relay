import { expect } from "@playwright/test";
import { setup, shoot, test } from "./app";

test.use({ demo: true });

test("résumé du jour : la conversation, son commit, la veille, puis la reprise", async ({
  page,
  stage,
}) => {
  await setup(page, stage, "done");
  const nav = page.getByRole("navigation", { name: "Navigation" });
  await nav.getByRole("button", { name: "Nouvelle session dans atelier-velo" }).click();
  await page.getByRole("menuitem", { name: "Claude Code" }).click();
  const field = page.getByRole("textbox", { name: "Message à Claude Code" });
  await expect(field).toBeFocused({ timeout: 15_000 });
  await field.fill("Vérifie les horaires du samedi");
  await field.press("Enter");
  await expect(page.getByRole("log", { name: "Conversation" })).toContainText("Reçu :");

  await nav.getByRole("button", { name: "Résumé du jour" }).click();
  const project = page.locator("section", {
    has: page.getByRole("heading", { name: "atelier-velo" }),
  });
  const row = project.getByRole("button", { name: /Vérifie les horaires du samedi/ });
  await expect(row).toContainText("Reçu : Vérifie", { timeout: 40_000 });
  await expect(page.getByRole("heading", { name: "Consommation" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Jour suivant" })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
  await shoot(page, "resume");

  await page.getByRole("button", { name: "Jour précédent" }).click();
  await expect(row).toBeHidden();
  await shoot(page, "resume-veille");
  for (let back = 0; back < 45; back++) {
    await page.getByRole("button", { name: "Jour précédent" }).click();
  }
  await expect(page.getByRole("heading", { name: "Rien ce jour-là" })).toBeVisible();
  await shoot(page, "resume-vide");
  for (let ahead = 0; ahead < 46; ahead++) {
    await page.getByRole("button", { name: "Jour suivant" }).click();
  }

  // La session terminée, la ligne rouvre la conversation passée.
  await nav
    .getByRole("button", { name: /^Actions de la session/ })
    .first()
    .click();
  await page.getByRole("menuitem", { name: "Terminer la session" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Terminer la session" }).click();
  await nav.getByRole("button", { name: "Résumé du jour" }).click();
  await page.route("**/call/api", (route) =>
    route.request().postData()?.includes("/v1/conversations/open")
      ? route.fulfill({ status: 400, json: { code: "folder_missing" } })
      : route.fallback(),
  );
  await row.click();
  await expect(page.getByText("Le dossier de cette conversation n’existe plus")).toBeVisible();
  await page.unroute("**/call/api");
  await row.click();
  await expect(page.getByRole("log", { name: "Conversation" })).toContainText(
    "Vérifie les horaires du samedi",
  );
});
