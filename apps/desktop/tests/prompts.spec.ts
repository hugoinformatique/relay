import { expect } from "@playwright/test";
import { setup, shoot, test } from "./app";

test.use({ demo: true });

test("demandes : enregistrer depuis la saisie, reprendre sans envoyer, ranger, programmer", async ({
  page,
  stage,
}) => {
  await setup(page, stage, "done");
  const nav = page.getByRole("navigation", { name: "Navigation" });
  await nav.getByRole("button", { name: "Nouvelle session dans atelier-velo" }).click();
  await page.getByRole("menuitem", { name: "Claude Code" }).click();
  const field = page.getByRole("textbox", { name: "Message à Claude Code" });
  await expect(field).toBeFocused({ timeout: 15_000 });

  const open = page.getByRole("button", { name: "Demandes enregistrées" });
  await field.fill("Lance les tests et résume les échecs.");
  await open.click();
  await expect(page.getByRole("status").filter({ hasText: "Aucune demande" })).toBeVisible();
  await page.getByRole("button", { name: "Enregistrer cette demande" }).click();
  const dialog = page.getByRole("dialog", { name: "Enregistrer une demande" });
  await expect(dialog.getByLabel("La demande")).toHaveValue(/^Lance les tests/);
  await expect(dialog.getByLabel("La proposer")).toContainText("Dans atelier-velo");
  await dialog.getByLabel("Nom").fill("Tests");
  await dialog.getByRole("button", { name: "Enregistrer" }).click();
  await expect(dialog).toBeHidden();

  // Au clavier : ouvrir, filtrer, choisir. Le brouillon reste, rien ne part.
  await field.fill("Avant tout.");
  await open.click();
  const search = page.getByRole("combobox", { name: "Filtrer les demandes" });
  await expect(search).toBeFocused();
  await search.fill("introuvable");
  await expect(page.getByText("Aucune demande ne correspond")).toBeVisible();
  await search.fill("test");
  await shoot(page, "demandes-saisie");
  await search.press("Enter");
  await expect(field).toHaveValue("Avant tout.\n\nLance les tests et résume les échecs.");
  await expect(field).toBeFocused();
  await expect(page.getByRole("log", { name: "Conversation" })).not.toContainText("Avant tout");
  await open.click();
  await search.press("Escape");
  await expect(search).toBeHidden();
  await expect(field).toBeFocused();

  await nav.getByRole("button", { name: "Réglages" }).click();
  await page.getByRole("button", { name: "Modifier Tests" }).click();
  const edit = page.getByRole("dialog", { name: "Modifier la demande" });
  await edit.getByLabel("Nom").fill("Tests du soir");
  await edit.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByText("Tests du soir")).toBeVisible();
  await page.getByText("Tests du soir").scrollIntoViewIfNeeded();
  await shoot(page, "demandes-reglages");

  await page.getByRole("button", { name: "Programmer Tests du soir" }).click();
  const form = page.getByRole("dialog", { name: "Programmer une tâche" });
  await expect(form.getByLabel("Nom")).toHaveValue("Tests du soir");
  await expect(form.getByLabel("Demander")).toHaveValue("Lance les tests et résume les échecs.");
  await expect(form.getByLabel("Dans", { exact: true })).toHaveValue(/atelier-velo$/);
  await form.getByRole("button", { name: "Annuler" }).click();

  // Supprimée ailleurs entre-temps : la confirmation le dit.
  await nav.getByRole("button", { name: "Réglages" }).click();
  await page.getByRole("button", { name: "Supprimer Tests du soir" }).click();
  const confirm = page.getByRole("dialog", { name: "Supprimer « Tests du soir » ?" });
  await page.route("**/call/api", (route) =>
    route.request().postData()?.includes('"DELETE"')
      ? route.fulfill({ status: 400, json: { code: "prompt_not_found" } })
      : route.fallback(),
  );
  await confirm.getByRole("button", { name: "Supprimer" }).click();
  await expect(confirm.getByRole("alert")).toBeVisible();
  await page.unroute("**/call/api");
  await confirm.getByRole("button", { name: "Supprimer" }).click();
  await expect(confirm).toBeHidden();
  await expect(page.getByText("Tests du soir", { exact: true })).toBeHidden();
});
