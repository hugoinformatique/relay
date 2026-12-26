import { expect, type Page } from "@playwright/test";
import { mkdir, rm, writeFile } from "node:fs/promises";
import { core, setup, shoot, test, type Stage } from "./app";

test.use({ demo: true });

/** Une conversation passée, comme Claude Code l'aurait laissée. */
async function past(stage: Stage, id: string, cwd: string, said: string) {
  // Rangé avant le journal de consommation de la démonstration, qui porte le même identifiant.
  const directory = `${stage.vps.home}/.claude/projects/-0${cwd.replace(/[^a-zA-Z0-9]/g, "-")}`;
  await mkdir(directory, { recursive: true });
  const line = {
    type: "user",
    uuid: id,
    sessionId: id,
    cwd,
    timestamp: new Date(Date.now() - 86_400_000).toISOString(),
    message: { role: "user", content: said },
    origin: { kind: "human" },
  };
  await writeFile(`${directory}/${id}.jsonl`, `${JSON.stringify(line)}\n`);
}

const palette = (page: Page) =>
  page.getByRole("dialog", { name: "Aller à une session, un projet ou une action" });
const open = async (page: Page) => {
  await page.keyboard.press("Control+Shift+K");
  return palette(page).getByRole("combobox");
};
const results = (page: Page) =>
  palette(page).getByRole("group", { name: "Dans les conversations" });

test("recherche : retrouver une conversation passée et la rouvrir", async ({ page, stage }) => {
  const project = `${stage.vps.home}/projets/atelier-velo`;
  await setup(page, stage, "done");
  await past(
    stage,
    "5ea7c400-0000-4000-8000-000000000001",
    project,
    "Prépare la remorque pour la livraison des vélos cargo",
  );
  await past(
    stage,
    "5ea7c400-0000-4000-8000-000000000002",
    project,
    `Réglages de la remorque ${"tressansespace".repeat(30)} et remorque`,
  );
  const input = await open(page);
  await input.fill("remorque");
  await expect(results(page).getByRole("option")).toHaveCount(2);
  await expect(results(page).locator("mark").first()).toHaveText("remorque");
  await shoot(page, "recherche-resultats");

  // Une commande exacte reste devant ce que le serveur a trouvé.
  await input.fill("réglages");
  await expect(results(page).getByRole("option")).toHaveCount(1);
  await expect(palette(page).getByRole("option", { selected: true })).toHaveText("Réglages");
  await shoot(page, "recherche-commande");

  await input.fill("introuvable-partout");
  await expect(palette(page)).toContainText("Aucune conversation ne contient ces mots");
  await shoot(page, "recherche-vide");

  await input.fill("cargo");
  await expect(results(page).getByRole("option")).toHaveCount(1);
  await expect(palette(page).getByRole("option", { selected: true })).toContainText("cargo");
  await input.press("Enter");
  await expect(palette(page)).toHaveCount(0);
  await expect(page.getByRole("log", { name: "Conversation" })).toContainText(
    "Prépare la remorque pour la livraison",
  );
  const sessions = async () => {
    const state = (await core(page, "state", {})) as { servers: { id: string }[] };
    const server = state.servers[0]?.id;
    return (await core(page, "api", { server, method: "GET", path: "/v1/sessions" })) as unknown[];
  };
  const count = (await sessions()).length;

  // La démonstration écrit, sous le même identifiant, un second journal fait de la seule
  // consommation : Claude Code n'en a qu'un par conversation.
  await rm(
    `${stage.vps.home}/.claude/projects/-demo-sessions/5ea7c400-0000-4000-8000-000000000001.jsonl`,
  );
  // Déjà ouverte, elle est montrée : aucune seconde session.
  await (await open(page)).fill("cargo");
  await results(page).getByRole("option").click();
  await expect(palette(page)).toHaveCount(0);
  expect(await sessions()).toHaveLength(count);
});

test("recherche : un dossier disparu se dit", async ({ page, stage }) => {
  await setup(page, stage, "done");
  await past(
    stage,
    "5ea7c400-0000-4000-8000-000000000003",
    `${stage.vps.home}/projets/disparu`,
    "Un tandem pour deux",
  );
  await (await open(page)).fill("tandem");
  await results(page).getByRole("option").click();
  await expect(page.getByRole("alert")).toContainText(
    "Le dossier de cette conversation n’existe plus",
  );
  await shoot(page, "recherche-dossier-disparu");
});
