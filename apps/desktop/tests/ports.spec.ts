import { expect, type Page } from "@playwright/test";
import { execFileSync, spawn, type ChildProcess } from "node:child_process";
import { once } from "node:events";
import { setup, test } from "./app";

test.use({ demo: true });

const SHOTS = process.env.SHOTS;
const APP = `
  const [kind, title] = process.argv.slice(1);
  const page = "<!doctype html><title>" + title + "</title><h1>" + title + "</h1>";
  require("node:http").createServer((request, response) => {
    response.writeHead(200, { "content-type": kind === "page" ? "text/html; charset=utf-8" : "application/json" });
    response.end(kind === "page" ? page : "{}");
  }).listen(0, "127.0.0.1", function () { console.log(String(this.address().port)); });
`;

/** Une app lancée dans ce dossier du serveur, comme par `npm run dev`. */
async function serve(cwd: string, kind: "page" | "api", title: string) {
  const child = spawn(process.execPath, ["-e", APP, "--", kind, title], {
    cwd,
    stdio: ["ignore", "pipe", "inherit"],
  });
  const [line] = (await once(child.stdout, "data")) as [Buffer];
  return { child, port: Number(line) };
}

async function stop(child: ChildProcess) {
  child.kill();
  await once(child, "exit");
}

test("l'app de chaque worktree s'ouvre d'un clic sur son port", async ({ page, stage }) => {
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
  const trees = execFileSync("git", ["worktree", "list", "--porcelain"], {
    cwd: project,
    encoding: "utf8",
  });
  const winter = /^worktree (.*)\n.*\nbranch refs\/heads\/entretien-hiver$/m.exec(trees)![1]!;
  const site = await serve(project, "page", "Atelier");
  const tree = await serve(winter, "page", "Entretien d’hiver");
  const api = await serve(winter, "api", "");
  const opened = async (click: () => Promise<void>): Promise<Page> => {
    const [tab] = await Promise.all([page.context().waitForEvent("page"), click()]);
    await tab.waitForLoadState();
    return tab;
  };

  try {
    await setup(page, stage, "done");
    const nav = page.getByRole("navigation", { name: "Navigation" });
    const rows = nav.getByRole("list", { name: "Apps en développement" });
    await expect(rows.getByRole("button")).toHaveCount(3);
    await expect(
      rows.getByRole("button", {
        name: `Ouvrir entretien-hiver dans le navigateur, port ${api.port}`,
      }),
    ).toHaveAttribute("title", /sans page d’accueil/);
    await shot("ports-barre");

    const first = await opened(() =>
      rows
        .getByRole("button", {
          name: `Ouvrir entretien-hiver dans le navigateur, port ${tree.port}`,
        })
        .click(),
    );
    await expect(first.getByRole("heading", { name: "Entretien d’hiver" })).toBeVisible();
    expect(new URL(first.url()).hostname).toBe("localhost");
    await first.close();

    // La page du projet : le port du dossier principal, puis celui de chaque copie de travail.
    await nav.getByRole("button", { name: /^atelier-velo/ }).click();
    const main = page.getByRole("main");
    await expect(main.getByRole("button", { name: /dans le navigateur, port/ })).toHaveCount(3);
    await shot("ports-projet-haut");
    const copy = main.getByRole("listitem").filter({ hasText: "entretien-hiver" }).last();
    await copy.scrollIntoViewIfNeeded();
    await shot("ports-projet");
    const second = await opened(() =>
      main.getByRole("button", { name: new RegExp(`port ${site.port}$`) }).click(),
    );
    await expect(second.getByRole("heading", { name: "Atelier" })).toBeVisible();
    await second.close();

    // Au clavier, par la palette.
    await page.keyboard.press("Control+Shift+K");
    await page
      .getByPlaceholder("Session, projet, action ou mots d’une conversation")
      .fill(`${tree.port}`);
    await expect(page.getByRole("option", { name: `${tree.port}` })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    await shot("ports-palette");
    const third = await opened(() => page.keyboard.press("Enter"));
    await expect(third.getByRole("heading", { name: "Entretien d’hiver" })).toBeVisible();
    await third.close();

    // À côté d'une session, avec l'état Git.
    if (SHOTS) {
      await nav.getByRole("button", { name: "Nouvelle session dans atelier-velo" }).click();
      await page.getByRole("menuitem", { name: "Claude Code" }).click();
      await expect(page.getByRole("complementary")).toContainText("Apps en développement");
      await page.waitForTimeout(1500);
      await shot("ports-session");
      await nav.getByRole("button", { name: /^atelier-velo/ }).click();
    }

    // Arrêtée juste avant le clic : l'app le dit. Puis sa ligne s'en va.
    await stop(site.child);
    await main.getByRole("button", { name: new RegExp(`port ${site.port}$`) }).click();
    await expect(page.getByText("Cette app ne répond plus")).toBeVisible();
    await shot("ports-arretee");
    await expect(rows.getByRole("button")).toHaveCount(2, { timeout: 15_000 });
  } finally {
    for (const { child } of [site, tree, api]) child.kill();
  }
});
