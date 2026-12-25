import { expect } from "@playwright/test";
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, writeFileSync } from "node:fs";
import { setup, test } from "./app";

test.use({ demo: true });

const SHOTS = process.env.SHOTS;

test("une session dans sa copie, puis une équipe, sans toucher au dossier du projet", async ({
  page,
  stage,
}) => {
  test.setTimeout(150_000);
  const shot = async (name: string) => {
    if (!SHOTS) return;
    for (const colorScheme of ["light", "dark"] as const) {
      await page.emulateMedia({ colorScheme });
      await page.waitForTimeout(500);
      await page.screenshot({ path: `${SHOTS}/${name}-${colorScheme}.png` });
    }
    await page.emulateMedia({ colorScheme: "light" });
  };
  const project = `${stage.vps.home}/projets/atelier-velo`;
  const copies = `${stage.vps.home}/worktrees`;
  const git = (folder: string, ...args: string[]) =>
    execFileSync("git", args, { cwd: folder }).toString();
  const before = git(project, "status", "--porcelain");

  await setup(page, stage, "done");
  const nav = page.getByRole("navigation", { name: "Navigation" });
  const dialog = page.getByRole("dialog", { name: "Nouvelle session" });
  const apart = async () => {
    await nav.getByRole("button", { name: "Nouvelle session dans atelier-velo" }).click();
    await page.getByRole("menuitem", { name: "Dans une copie ou en équipe…" }).click();
    await expect(dialog.getByRole("radio", { name: "Dans une copie" })).toBeChecked();
  };

  // Une copie à part, avec sa branche, rangée sous le même projet.
  await apart();
  await expect(dialog.getByText(/Vos modifications en cours n’y sont pas/)).toBeVisible();
  await dialog.getByLabel("Nom de la copie, facultatif").fill("Page d’été");
  await shot("copies-1-choix");
  await dialog.getByRole("button", { name: "Ouvrir la session" }).click();
  await expect(nav.getByRole("button", { name: /^Page d’été/ })).toBeVisible();
  const copy = `${copies}/atelier-velo-page-d-ete`;
  expect(git(copy, "branch", "--show-current").trim()).toBe("page-d-ete");
  const graph = page.getByRole("list", { name: "Historique des branches" });
  await expect(graph.getByText("Branche page-d-ete").first()).toBeVisible();
  await shot("copies-2-session");

  // Une équipe : celle qui dirige ouvre ses agents avec les outils de Relay.
  await apart();
  await dialog.getByRole("radio", { name: "En équipe" }).click();
  await shot("copies-3-equipe-choix");
  await dialog.getByRole("button", { name: "Ouvrir la session" }).click();
  await expect(dialog).toBeHidden();
  const message = page.getByRole("textbox", { name: /message/i });
  await message.fill("équipe");
  await message.press("Enter");
  const team = nav.getByRole("list", { name: /^Équipe de / });
  await expect(team.getByRole("button", { name: /^Page des tarifs/ })).toBeVisible();
  await expect(team.getByRole("button", { name: /^Page de contact/ })).toBeVisible();
  await expect(page.getByText(/Relay : « Page de contact » a rendu la main/)).toBeVisible({
    timeout: 40_000,
  });
  await shot("copies-4-equipe");
  expect(git(project, "status", "--porcelain")).toBe(before);

  // Du travail non enregistré : la copie reste, et l'écran dit pourquoi.
  writeFileSync(`${copy}/hiver.html`, "<h1>Été</h1>");
  await nav.getByRole("button", { name: "Actions de la session Page d’été" }).click();
  await page.getByRole("menuitem", { name: "Terminer la session" }).click();
  await page.getByRole("checkbox", { name: "Retirer aussi sa copie de travail" }).click();
  await shot("copies-5-fin");
  await page.getByRole("dialog").getByRole("button", { name: "Terminer la session" }).click();
  await expect(nav.getByRole("button", { name: /^Page d’été/ })).toHaveCount(0);
  expect(existsSync(copy)).toBe(true);
  await nav.getByRole("button", { name: /^atelier-velo/ }).click();
  await page.getByRole("button", { name: "Retirer la copie page-d-ete" }).click();
  const removal = page.getByRole("dialog", { name: "Retirer la copie « page-d-ete » ?" });
  await removal.getByRole("button", { name: "Retirer la copie" }).click();
  await expect(removal.getByRole("alert")).toBeVisible();
  await shot("copies-6-refus");
  git(copy, "clean", "-fdq");
  await removal.getByRole("button", { name: "Retirer la copie" }).click();
  await expect(removal).toBeHidden();
  await expect(page.getByRole("button", { name: "Retirer la copie page-d-ete" })).toHaveCount(0);
  expect(readdirSync(copies)).not.toContain("atelier-velo-page-d-ete");
  await shot("copies-7-projet");
});
