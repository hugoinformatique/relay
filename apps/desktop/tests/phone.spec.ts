import { expect } from "@playwright/test";
import { setup, test } from "./app";

test("ajouter un iPhone : sans Tailscale, l’app dit pourquoi", async ({ page, stage }) => {
  await setup(page, stage, "done");
  const nav = page.getByRole("navigation", { name: "Navigation" });
  await nav.getByRole("button", { name: "Réglages" }).click();
  await page.getByRole("button", { name: "Ajouter un iPhone" }).click();
  const dialog = page.getByRole("dialog", { name: "Ajouter un iPhone" });
  await expect(dialog.getByRole("alert")).toContainText("Tailscale");
  await dialog.getByRole("button", { name: "Fermer" }).click();
  await expect(dialog).toBeHidden();
});
