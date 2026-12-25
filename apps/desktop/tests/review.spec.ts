import { expect } from "@playwright/test";
import { execFileSync } from "node:child_process";
import { chmodSync, rmSync, writeFileSync } from "node:fs";
import { setup, shoot, test } from "./app";

test.use({ demo: true });

test("relire les modifications d'une session, demander une correction, puis enregistrer", async ({
  page,
  stage,
}) => {
  test.setTimeout(120_000);
  const project = `${stage.vps.home}/projets/atelier-velo`;
  const git = (...args: string[]) => execFileSync("git", args, { cwd: project }).toString();
  git("config", "user.name", "Camille");
  git("config", "user.email", "camille@example.com");
  const before = git("rev-parse", "HEAD");
  const hook = `${project}/.git/hooks/pre-commit`;
  writeFileSync(hook, "#!/bin/sh\necho 'src/creneaux.ts:1 variable jamais lue' >&2\nexit 1\n");
  chmodSync(hook, 0o755);

  await setup(page, stage, "done");
  const nav = page.getByRole("navigation", { name: "Navigation" });
  await nav.getByRole("button", { name: "Nouvelle session dans atelier-velo" }).click();
  await page.getByRole("menuitem", { name: /^Claude Code/ }).click();
  const inspector = page.getByRole("complementary", { name: "Modifications du projet" });
  await inspector.getByRole("button", { name: "Relire et enregistrer" }).click();

  await expect(page.getByRole("heading", { name: "Relire avant d’enregistrer" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "3 fichiers" })).toBeVisible();
  await expect(page.getByText('export const samedi = ["9h", "12h"];')).toBeVisible();
  await shoot(page, "relecture-1");

  // La correction se demande à la session d'où l'on vient, sans rien envoyer.
  const row = page.getByRole("listitem").filter({ hasText: "src/creneaux.ts" });
  await row.getByRole("button", { name: "Demander une correction" }).click();
  const composer = page.getByRole("textbox", { name: /message/i });
  await expect(composer).toHaveValue("Dans src/creneaux.ts : ");
  await composer.fill("");
  await inspector.getByRole("button", { name: "Relire et enregistrer" }).click();

  const save = page.getByRole("button", { name: /^Enregistrer \d/ });
  await expect(save).toHaveAttribute("aria-disabled", "true");
  await page.getByRole("checkbox", { name: "Enregistrer src/creneaux.ts" }).uncheck();
  await expect(page.getByRole("heading", { name: "2 fichiers sur 3" })).toBeVisible();
  await page.getByLabel("Message du commit").fill("Ouvrir le samedi matin");
  await save.click();

  // Refusé par le projet : ce qu'il répond se lit sans rien déplier.
  await expect(page.getByText("Le commit est refusé")).toBeVisible();
  await expect(page.getByText("src/creneaux.ts:1 variable jamais lue")).toBeVisible();
  await expect(page.getByRole("button", { name: "Demander à l’agent" })).toBeVisible();
  await shoot(page, "relecture-2-refus");
  expect(git("rev-parse", "HEAD")).toBe(before);

  // Un agent écrit entre la lecture et l'enregistrement.
  rmSync(hook);
  writeFileSync(`${project}/src/horaires.ts`, 'export const heures = ["8h", "18h"];\n');
  await save.click();
  await expect(page.getByText("Les fichiers ont changé depuis votre lecture")).toBeVisible();
  await page.getByRole("alert").getByRole("button", { name: "Relire les fichiers" }).click();
  await expect(page.getByText('export const heures = ["8h", "18h"];')).toBeVisible();
  await expect(page.getByLabel("Message du commit")).toHaveValue("Ouvrir le samedi matin");
  await page.getByRole("checkbox", { name: "Enregistrer src/creneaux.ts" }).uncheck();
  await save.click();
  await expect(page.getByText(/^Enregistré dans le commit /)).toBeVisible();
  await expect(page.getByRole("heading", { name: "1 fichier" })).toBeVisible();
  await shoot(page, "relecture-3-enregistre");
  expect(git("log", "-1", "--format=%an %s").trim()).toBe("Camille Ouvrir le samedi matin");
  expect(git("show", "--name-only", "--format=").trim().split("\n")).toEqual([
    "src/components/Reservation.astro",
    "src/horaires.ts",
  ]);
  expect(git("status", "--porcelain")).toBe("?? src/creneaux.ts\n");

  // Depuis le projet, le reste s'enregistre avec le clavier.
  await nav
    .getByRole("button", { name: /^atelier-velo/ })
    .first()
    .click();
  await page.getByRole("main").getByRole("button", { name: "Relire et enregistrer" }).click();
  await expect(page.getByRole("button", { name: "Demander une correction" })).toHaveCount(0);
  await page.getByLabel("Message du commit").fill("Créneaux de réservation");
  await page.keyboard.press("Control+Enter");
  await expect(page.getByRole("heading", { name: "Tout est enregistré" })).toBeVisible();
  await shoot(page, "relecture-4-fini");
  expect(git("status", "--porcelain")).toBe("");

  // Une copie que plus aucune session n'occupe se relit depuis sa ligne.
  const copy = `${stage.vps.home}/copies/entretien-hiver`;
  writeFileSync(`${copy}/src/rappel.ts`, "export const rappel = 21;\n");
  await page.getByRole("button", { name: "Retour à atelier-velo" }).click();
  await page.getByRole("button", { name: "Relire la copie entretien-hiver" }).click();
  await expect(page.getByText("export const rappel = 21;")).toBeVisible();
  await shoot(page, "relecture-5-copie");
  await page.getByLabel("Message du commit").fill("Rappel trois semaines avant");
  await page.getByRole("button", { name: "Enregistrer 1 fichier" }).click();
  await expect(page.getByRole("heading", { name: "Tout est enregistré" })).toBeVisible();
  expect(git("log", "-1", "--format=%s", "entretien-hiver").trim()).toBe(
    "Rappel trois semaines avant",
  );
});
