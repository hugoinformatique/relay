import { expect } from "@playwright/test";
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { setup, test } from "./app";

test.use({ demo: true });

const SHOTS = process.env.SHOTS;

test("les sous-agents poussent sous leur session, les branches avancent à côté", async ({
  page,
  stage,
}) => {
  test.setTimeout(120_000);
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
  const git = (...args: string[]) =>
    execFileSync("git", ["-c", "user.name=Camille", "-c", "user.email=c@example.com", ...args], {
      cwd: project,
    });

  await setup(page, stage, "done");
  const nav = page.getByRole("navigation", { name: "Navigation" });
  await nav.getByRole("button", { name: "Nouvelle session dans atelier-velo" }).click();
  await page.getByRole("menuitem", { name: "Claude Code" }).click();
  const agents = nav.getByRole("list", { name: "Sous-agents" });
  await expect(agents.getByRole("button")).toHaveCount(2);
  await expect(agents.getByRole("button", { name: /Relire les horaires.*terminé/ })).toBeVisible();
  const running = agents.getByRole("button", { name: /Relire la grille des tarifs.*en cours/ });

  const graph = page.getByRole("list", { name: "Historique des branches" });
  await expect(graph.getByText("Choix du vélo à réviser")).toBeVisible();
  await expect(graph.getByText("Branche reservation-en-ligne")).toBeVisible();
  await expect(graph.getByText("Branche entretien-hiver, ouverte ailleurs")).toBeVisible();
  await expect(graph.getByText("Branche main")).toBeVisible();
  await expect(graph.getByText("3 fichiers modifiés")).toBeVisible();
  await shot("branches-1");

  // Depuis le terminal, un sous-agent ouvre sa conversation dans le chat.
  await page.getByRole("radio", { name: "Mode terminal" }).click();
  await running.click();
  await expect(page.getByRole("radio", { name: "Mode chat" })).toBeChecked();
  await expect(running).toHaveAttribute("aria-current", "true");
  await expect(page.getByRole("region", { name: /Relire la grille des tarifs/ })).toBeVisible();
  await shot("branches-2");
  await page.getByRole("button", { name: "Revenir à la conversation" }).click();
  await expect(running).not.toHaveAttribute("aria-current");

  // L'agent enregistre son travail, puis la branche rejoint main : le dessin suit sans rien toucher.
  const rows = graph.getByRole("listitem");
  const before = await rows.count();
  git("add", "-A");
  git("commit", "-qm", "Créneaux du samedi");
  await expect(rows.first().getByText("Créneaux du samedi")).toBeVisible();
  await expect(graph.getByText("Pas encore enregistré")).toHaveCount(0);
  await expect(nav.getByRole("button", { name: /^atelier-velo/ })).not.toContainText("modif");
  await expect(rows).toHaveCount(before);
  git("switch", "-q", "main");
  writeFileSync(`${project}/README.md`, "# Atelier vélo\n\nOuvert le samedi.\n");
  git("commit", "-qam", "Annoncer l'ouverture du samedi");
  git("merge", "-q", "--no-ff", "-m", "Fusion de la réservation en ligne", "reservation-en-ligne");
  await expect(rows.first().getByText("Fusion de la réservation en ligne")).toBeVisible();
  await shot("branches-3");

  // La page du projet montre le même dessin.
  await nav.getByRole("button", { name: /^atelier-velo/ }).click();
  await expect(page.getByRole("heading", { name: "Historique des branches" })).toBeVisible();
  const drawn = page.getByRole("list", { name: "Historique des branches" });
  await expect(drawn.getByText("Branche main")).toBeVisible();
  await drawn.evaluate((list) => list.scrollIntoView({ block: "center" }));
  await shot("branches-4");
});
