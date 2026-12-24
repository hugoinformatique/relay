import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, type Page } from "@playwright/test";
import { expectScreen, setup, test, type Stage } from "./app";

test.use({ demo: true });

const SHOTS = process.env.RELAY_SHOTS;

async function shoot(page: Page, name: string) {
  if (!SHOTS) return;
  for (const width of [1180, 760]) {
    await page.setViewportSize({ width, height: 900 });
    for (const colorScheme of ["light", "dark"] as const) {
      await page.emulateMedia({ colorScheme });
      await page.waitForTimeout(350);
      await page.screenshot({ path: `${SHOTS}/${name}-${width}-${colorScheme}.png` });
    }
  }
  await page.emulateMedia({ colorScheme: "light" });
  await page.setViewportSize({ width: 1180, height: 760 });
}

/** Fichier qui pilote le faux Claude. */
const demo = ({ vps }: Stage, name: string) => join(vps.home, ".demo", name);

// L'agent lit la dernière version publiée avec curl : celui-ci répond seul, sans réseau.
test.beforeEach(({ stage }) => {
  mkdirSync(demo(stage, ""), { recursive: true });
  const curl = join(stage.vps.home, ".outils/curl");
  writeFileSync(
    curl,
    `#!/bin/sh
echo "$*" >> "$HOME/.demo/curl.log"
case "$*" in
  *registry.npmjs.org/@anthropic-ai/claude-code/*)
    printf '{"version":"%s"}' "$(cat "$HOME/.demo/latest" 2>/dev/null || echo 2.1.352)" ;;
  *) exit 22 ;;
esac
`,
  );
  chmodSync(curl, 0o755);
});

test("compte : le bandeau annonce l'expiration, puis disparaît après la reconnexion", async ({
  page,
  stage,
}) => {
  const soon = new Date(Date.now() + 2.5 * 86_400_000).toISOString();
  writeFileSync(demo(stage, "expires"), soon);
  await setup(page, stage, "done");
  const banner = page
    .getByRole("status")
    .filter({ hasText: "La connexion de Claude Code expire dans 2 jours" });
  await expect(banner).toBeVisible();
  await shoot(page, "bandeau-expiration");

  await banner.getByRole("button", { name: "Se reconnecter" }).click();
  const dialog = page.getByRole("dialog");
  await expectScreen(page, "appuyez sur Entrée");
  await expect(dialog.locator(".xterm-helper-textarea:focus")).toBeAttached();
  await page.keyboard.press("Enter");
  await expect(dialog.getByRole("heading", { name: "Compte connecté" })).toBeVisible();
  await shoot(page, "compte-connecte");
  await dialog.getByRole("button", { name: "Fermer" }).first().click();
  await expect(dialog).toHaveCount(0);
  await expect(banner).toHaveCount(0);
});

test("MCP : un serveur à reconnecter redevient connecté", async ({ page, stage }) => {
  writeFileSync(
    demo(stage, "mcp"),
    [
      "documentation: https://docs.example.com/mcp (HTTP) - ! Needs authentication",
      "claude.ai Agenda: https://agenda.example.com/mcp - ✔ Connected",
      "claude.ai Messagerie: https://courriel.example.com/mcp - ! Needs authentication",
    ].join("\n"),
  );
  await setup(page, stage, "done");
  await page.getByRole("button", { name: "MCP et consignes" }).click();
  const row = page.getByRole("listitem").filter({
    has: page.locator("strong", { hasText: /^documentation$/ }),
  });
  await expect(row).toContainText("À reconnecter");
  await expect(
    page.getByRole("listitem").filter({ hasText: "Agenda" }).getByText("Connecté"),
  ).toBeVisible();
  // Un connecteur jamais relié reste replié.
  const idle = page.getByRole("button", { name: "Se connecter à claude.ai Messagerie" });
  await expect(idle).toBeHidden();
  await shoot(page, "mcp-a-reconnecter");
  await page.getByText("Un autre serveur disponible").click();
  await expect(idle).toBeVisible();
  await shoot(page, "mcp-connecteurs");

  await row.getByRole("button", { name: "Se reconnecter à documentation" }).click();
  const dialog = page.getByRole("dialog");
  await expectScreen(page, "Collez l'adresse obtenue");
  await expect(dialog.locator(".xterm-helper-textarea:focus")).toBeAttached();
  await shoot(page, "mcp-terminal");
  await dialog.locator(".xterm-helper-textarea").focus();
  await page.keyboard.type("http://localhost/retour?code=demo\n");
  await expectScreen(page, "documentation est connecté");
  await dialog.getByRole("button", { name: "Fermer" }).first().click();
  await expect(row).toContainText("Connecté");
  await expect(row.getByRole("button", { name: /Se reconnecter/ })).toHaveCount(0);
  await shoot(page, "mcp-connecte");
});

test("mise à jour : la session ouverte est fermée, puis rouverte avec la nouvelle version", async ({
  page,
  stage,
}) => {
  writeFileSync(demo(stage, "latest"), "2.1.360");
  await setup(page, stage, "done");
  const nav = page.getByRole("navigation", { name: "Navigation" });
  await nav.getByRole("button", { name: "Nouvelle session dans atelier-velo" }).click();
  await page.getByRole("menuitem", { name: "Claude Code" }).click();
  const field = page.getByRole("textbox", { name: "Message à Claude Code" });
  await expect(field).toBeFocused();

  await nav.getByRole("button", { name: "Réglages" }).click();
  const tool = page
    .getByRole("listitem")
    .filter({ has: page.locator("strong", { hasText: /^Claude Code$/ }) });
  await expect(tool).toContainText("Version 2.1.352, 2.1.360 disponible");
  await expect(
    page.getByRole("checkbox", { name: "Mettre à jour mes outils automatiquement" }),
  ).not.toBeChecked();
  await tool.scrollIntoViewIfNeeded();
  await shoot(page, "reglages-outils");

  await tool.getByRole("button", { name: "Mettre à jour" }).click();
  const dialog = page.getByRole("dialog", { name: "Mettre à jour Claude Code" });
  await expect(dialog).toContainText("s’en sert");
  await shoot(page, "fenetre-mise-a-jour");
  await dialog.getByRole("button", { name: "Fermer la session et mettre à jour" }).click();
  await expect(tool.getByText("Version 2.1.360", { exact: true })).toBeVisible({ timeout: 40_000 });
  await expect(tool.getByRole("button", { name: "Mettre à jour" })).toHaveCount(0);
  await shoot(page, "reglages-a-jour");

  // La même conversation est relancée, et elle répond.
  const launches = () =>
    existsSync(demo(stage, "launches"))
      ? readFileSync(demo(stage, "launches"), "utf8").trim().split("\n")
      : [];
  await expect.poll(() => launches().length).toBe(2);
  const [first, second] = launches();
  expect(second).toBe(`resume ${first?.split(" ")[1]}`);
  await page.getByRole("tab").first().click();
  await field.fill("Bonjour");
  await field.press("Enter");
  await expect(page.getByRole("log", { name: "Conversation" })).toContainText("Reçu : Bonjour");
  await shoot(page, "session-rouverte");
  expect(readFileSync(demo(stage, "curl.log"), "utf8")).toContain("registry.npmjs.org");
});
