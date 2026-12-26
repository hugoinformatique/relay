import { expect, type Page } from "@playwright/test";
import { execFileSync } from "node:child_process";
import { mkdir, writeFile } from "node:fs/promises";
import { core, setup, shoot, test } from "./app";

test.use({ demo: true });

const nav = (page: Page) => page.getByRole("navigation", { name: "Navigation" });
const tickets = async (page: Page) => {
  await nav(page)
    .getByRole("button", { name: /^Pull requests/ })
    .click();
  await page.getByRole("radio", { name: "Tickets" }).click();
};

test("tickets : lire un ticket et le confier à un agent dans une copie", async ({
  page,
  stage,
}) => {
  await setup(page, stage, "done");
  await tickets(page);
  await expect(page.getByRole("heading", { name: "Un ticket vous est confié" })).toBeVisible();
  await expect(page.getByRole("button", { name: /Afficher le prix/ })).toContainText(
    "Pull request #14 ouverte",
  );
  await shoot(page, "tickets-liste");

  await page.getByRole("button", { name: /^Le créneau du samedi/ }).click();
  await expect(page.getByText("Libellés : anomalie et réservation")).toBeVisible();
  await expect(page.getByText("Vu aussi le 8 mai")).toBeVisible();
  await shoot(page, "tickets-detail");
  await page.getByRole("button", { name: "Confier à un agent" }).click();
  const dialog = page.getByRole("dialog", { name: "Confier ce ticket à un agent" });
  await expect(dialog).toContainText("la consigne de ne pas la fusionner");
  await dialog.getByLabel("Vos consignes, facultatives").fill("Commence par un test");
  await shoot(page, "tickets-confier");
  await dialog.getByRole("button", { name: "Confier le ticket" }).click();

  const thread = page.getByRole("log", { name: "Conversation" });
  await expect(thread).toContainText("Traite le ticket #21", { timeout: 30_000 });
  await expect(thread).toContainText("Commence par un test");
  const copies = execFileSync("git", ["worktree", "list"], {
    cwd: `${stage.vps.home}/projets/atelier-velo`,
    encoding: "utf8",
  });
  expect(copies).toContain("ticket-21-");

  await tickets(page);
  await expect(page.getByRole("button", { name: /^Le créneau du samedi/ })).toContainText(
    "Une session s’en occupe",
  );
  await page.getByRole("button", { name: /^Le créneau du samedi/ }).click();
  await expect(page.getByRole("button", { name: "Confier à un agent" })).toHaveCount(0);
  await page.getByRole("button", { name: "Ouvrir la session" }).click();
  await expect(thread).toContainText("Traite le ticket #21");
});

test("tickets : un ticket pris entre-temps est refusé, textes pénibles compris", async ({
  page,
  stage,
}) => {
  const long = "Motsansaucunespacequinefinitjamais".repeat(8);
  await mkdir(`${stage.vps.home}/.demo`, { recursive: true });
  await writeFile(
    `${stage.vps.home}/.demo/issues.json`,
    JSON.stringify(
      Array.from({ length: 30 }, (_, index) => ({
        number: 100 + index,
        title: index === 0 ? long : `Ticket numéro ${index}`,
        author: long.slice(0, 39),
        labels: [long.slice(0, 50), "deux mots"],
        hours: index + 1,
        body: `${long}\n\n![image](https://example.com/pixel.png)`,
      })),
    ),
  );
  await setup(page, stage, "done");
  await tickets(page);
  await expect(page.getByRole("heading", { name: "30 tickets ouverts" })).toBeVisible();
  await shoot(page, "tickets-penibles-liste");
  await page.getByRole("button", { name: new RegExp(`^${long.slice(0, 30)}`) }).click();
  await expect(page.getByRole("img", { name: "image" })).toHaveCount(0);
  await shoot(page, "tickets-penibles-detail");
  const wide = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(wide).toBeLessThanOrEqual(0);

  await page.getByRole("button", { name: "Confier à un agent" }).click();
  const dialog = page.getByRole("dialog", { name: "Confier ce ticket à un agent" });
  await expect(dialog.getByRole("button", { name: "Confier le ticket" })).not.toHaveAttribute(
    "aria-disabled",
  );
  // Un autre appareil le confie pendant que la fenêtre est ouverte.
  const state = (await core(page, "state", {})) as { servers: { id: string }[] };
  const server = state.servers[0]?.id;
  const projects = (await core(page, "api", {
    server,
    method: "GET",
    path: "/v1/projects",
  })) as { id: string; name: string }[];
  const project = projects.find(({ name }) => name === "atelier-velo")?.id;
  await core(page, "api", {
    server,
    method: "POST",
    path: `/v1/projects/${project}/issues/100/start`,
    body: { kind: "claude" },
  });
  await dialog.getByRole("button", { name: "Confier le ticket" }).click();
  await expect(dialog.getByRole("alert")).toContainText("Une session s’occupe déjà de ce ticket");
  await expect(dialog.getByRole("button", { name: "Ouvrir la session" })).toBeVisible();
  await shoot(page, "tickets-deja-pris");
  // La fiche relue propose la session ouverte ailleurs à la place, sans sortir de la fenêtre.
  await expect(dialog.getByRole("button", { name: "Confier le ticket" })).toBeHidden();
  await dialog.getByRole("button", { name: "Ouvrir la session" }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole("log", { name: "Conversation" })).toBeVisible();
});
