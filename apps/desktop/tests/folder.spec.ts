import { expect } from "@playwright/test";
import { mkdirSync, writeFileSync } from "node:fs";
import { setup, test } from "./app";

test.use({ demo: true });

const SHOTS = process.env.SHOTS;

test("un nouveau dossier s'approuve dans le chat, une fois ou pour toujours", async ({
  page,
  stage,
}) => {
  mkdirSync(`${stage.vps.home}/.demo`, { recursive: true });
  writeFileSync(`${stage.vps.home}/.demo/ask-folder`, "");
  await setup(page, stage, "done");
  const nav = page.getByRole("navigation", { name: "Navigation" });
  const open = async (project: string) => {
    await nav.getByRole("button", { name: `Nouvelle session dans ${project}` }).click();
    await page.getByRole("menuitem", { name: "Claude Code" }).click();
    await expect(page.getByRole("tab", { selected: true })).toContainText(project);
  };
  const ask = page.getByRole("group", { name: "Travailler dans ce dossier ?" });
  const field = page.getByRole("textbox", { name: "Message à Claude Code" });

  await open("facturation");
  await expect(ask).toContainText("/facturation");
  await expect(nav.getByText("à répondre")).toBeVisible();
  if (SHOTS) {
    await page.waitForTimeout(2500);
    await page.screenshot({ path: `${SHOTS}/dossier.png` });
  }
  await ask.getByRole("button", { name: /Approuver ce dossier/ }).click();
  await expect(field).toBeVisible();
  await expect(ask).toBeHidden();
  await expect(nav.getByText("à répondre")).toBeHidden();

  await open("notes");
  await ask.getByRole("button", { name: /Approuver tous les dossiers/ }).click();
  await expect(ask).toBeHidden();
  await open("atelier-velo");
  await expect(field).toBeVisible();
  await expect(ask).toBeHidden();

  // Le choix se retrouve, et se reprend, dans les réglages.
  await nav.getByRole("button", { name: "Réglages" }).click();
  const setting = page.getByRole("checkbox", { name: /Approuver les nouveaux dossiers/ });
  await expect(setting).toBeChecked();
  // La case change avant que le serveur ait répondu.
  const saved = page.waitForResponse((response) => {
    const sent = response.request().postData() ?? "";
    return sent.includes("/v1/folders/trust") && sent.includes("PUT");
  });
  await setting.click();
  await expect(setting).not.toBeChecked();
  await saved;
  await page.reload();
  await nav.getByRole("button", { name: "Réglages" }).click();
  await expect(setting).not.toBeChecked();
});
