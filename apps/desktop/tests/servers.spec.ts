import { expect } from "@playwright/test";
import { configure, core, finish, setup, shoot, test } from "./app";

test.use({ demo: true, second: true });

test("deux serveurs : ajouter, passer de l'un à l'autre, voir qui attend ailleurs", async ({
  page,
  stage,
}) => {
  test.setTimeout(150_000);
  await setup(page, stage, "done");
  const nav = page.getByRole("navigation", { name: "Navigation" });
  const rename = async (name: string) => {
    const state = (await core(page, "state", {})) as { servers: { id: string }[] };
    const { id } = state.servers.at(-1)!;
    await core(page, "server_rename", { server: id, name });
    await page.reload();
    await nav.getByRole("button", { name: new RegExp(`^${name}`) }).waitFor();
    return id;
  };
  const first = await rename("Atelier");
  const menu = (name: string) => nav.getByRole("button", { name: new RegExp(`^${name}`) }).click();

  // On peut renoncer avant d'avoir commencé.
  await menu("Atelier");
  await page.getByRole("menuitem", { name: "Ajouter un serveur" }).click();
  await page.getByRole("button", { name: "Revenir à Atelier" }).click();
  await nav.getByRole("button", { name: /^atelier-velo/ }).waitFor();

  await menu("Atelier");
  await page.getByRole("menuitem", { name: "Ajouter un serveur" }).click();
  await configure(page, stage.vps.second!, stage.vps.password, "network");
  // Une configuration laissée en route se retrouve dans le menu.
  await page.getByRole("button", { name: "Revenir à Atelier" }).click();
  await menu("Atelier");
  await shoot(page, "serveurs-menu");
  await page.getByRole("menuitem", { name: /configuration à finir/ }).click();
  await finish(page);
  const second = await rename("Bureau");
  expect(second).not.toBe(first);

  // Chaque serveur a ses sessions. Celle qui attend se signale depuis l'autre.
  await nav.getByRole("button", { name: "Nouvelle session dans facturation" }).click();
  await page.getByRole("menuitem", { name: "Claude Code" }).click();
  const field = page.getByRole("textbox", { name: "Message à Claude Code" });
  await field.fill("question");
  await field.press("Enter");
  const question = page.getByRole("group", { name: "Quels créneaux proposer le samedi ?" });
  await expect(question).toBeVisible();
  await menu("Bureau");
  await page.getByRole("menuitem", { name: "Atelier" }).click();
  await expect(question).toBeHidden();
  await expect(page.getByRole("tab")).toHaveCount(0);
  await expect(
    nav.getByRole("button", { name: /^Atelier.*1 session attend votre réponse/ }),
  ).toBeVisible();
  await menu("Atelier");
  await shoot(page, "serveurs-attente");
  await page.getByRole("menuitem", { name: /^Bureau.*1 à répondre/ }).click();
  await expect(question).toBeVisible();

  // Le choix survit à la fermeture de l'app ; retirer un serveur ramène à l'autre.
  await page.reload();
  await expect(question).toBeVisible();
  await nav.getByRole("button", { name: "Réglages" }).click();
  await page.getByRole("button", { name: "Retirer ce serveur…" }).click();
  await page.getByRole("button", { name: "Tout retirer du serveur" }).click();
  await nav.getByRole("button", { name: /^Atelier/ }).waitFor();
  await menu("Atelier");
  await expect(page.getByRole("menuitem", { name: "Bureau" })).toHaveCount(0);
});
