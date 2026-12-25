import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, type Page } from "@playwright/test";
import { core, setup, test, type Stage } from "./app";

test.use({ demo: true });

const SHOTS = process.env.SHOTS;

async function shoot(page: Page, name: string) {
  if (!SHOTS) return;
  for (const colorScheme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme });
    await page.waitForTimeout(400);
    await page.screenshot({ path: `${SHOTS}/${name}-${colorScheme}.png` });
  }
  await page.emulateMedia({ colorScheme: "light" });
}

/** Un second compte Claude Code, dont les limites sont déjà connues. */
async function second(page: Page, { vps }: Stage, five: [number, number], week: [number, number]) {
  const dir = join(vps.home, ".claude-perso");
  mkdirSync(join(dir, "projects"), { recursive: true });
  writeFileSync(join(dir, "demo-limits"), [...five, ...week].join(" "));
  const window = ([used_percentage, left]: [number, number]) => ({
    used_percentage,
    resets_at: Math.floor(Date.now() / 1000) + left,
  });
  execFileSync(join(vps.home, ".local/bin/relay-agent"), ["statusline"], {
    env: { HOME: vps.home, PATH: "/usr/bin:/bin", CLAUDE_CONFIG_DIR: dir },
    input: JSON.stringify({ rate_limits: { five_hour: window(five), seven_day: window(week) } }),
  });
  const state = (await core(page, "state", {})) as { servers: { id: string }[] };
  await core(page, "api", {
    server: state.servers[0]?.id,
    method: "POST",
    path: "/v1/accounts",
    body: { tool: "claude", label: "Perso", config_dir: dir },
  });
  // L'agent relit les limites au plus toutes les dix secondes.
  const usage = { server: state.servers[0]?.id, method: "GET", path: "/v1/usage?days=1" };
  await expect
    .poll(async () => JSON.stringify(await core(page, "api", usage)), { timeout: 15_000 })
    .toContain(`"used_percent":${five[0]}`);
}

test("le compte qui se renouvelle bientôt est conseillé, et prend la suite à la limite", async ({
  page,
  stage,
}) => {
  test.setTimeout(90_000);
  await setup(page, stage, "done");
  await second(page, stage, [12, 1200], [40, 3 * 86_400]);
  const nav = page.getByRole("navigation", { name: "Navigation" });
  await nav.getByRole("button", { name: "atelier-velo", exact: false }).first().click();
  await page.getByRole("button", { name: "Nouvelle session", exact: true }).first().click();
  const dialog = page.getByRole("dialog");
  const best = dialog.getByRole("radio", { name: "Claude Code, Perso, conseillé" });
  await expect(best).toBeChecked();
  await expect(
    dialog.getByText(/^Conseillé : les 5 heures se renouvellent dans (19|20) min, reste 88 %$/),
  ).toBeVisible();
  await page.waitForTimeout(SHOTS ? 700 : 0);
  await shoot(page, "nouvelle-session");

  // Le conseil ne décide pas : l'autre compte reste au choix.
  await dialog.getByRole("radio", { name: "Claude Code, Principal" }).click();
  await expect(best).not.toBeChecked();
  await dialog.getByRole("radio", { name: "Mode chat" }).click();
  await dialog.getByRole("button", { name: "Ouvrir la session" }).click();
  const field = page.getByRole("textbox", { name: "Message à Claude Code" });
  await expect(field).toBeVisible();
  const line = nav.getByRole("meter", { name: /42 % des 5 heures utilisés/ });
  await expect(line).toBeVisible({ timeout: 20_000 });
  await expect(nav.getByRole("meter", { name: /83 % des 7 jours utilisés/ })).toBeVisible();
  await shoot(page, "barre-laterale");

  await field.fill("limite");
  await field.press("Enter");
  const banner = page
    .getByRole("status")
    .filter({ hasText: /^Principal a atteint sa limite, retour (demain )?à \d\d:\d\d/ });
  await expect(banner).toBeVisible();
  await expect(nav.getByText(/^Limite, retour (demain )?à \d\d:\d\d$/)).toBeVisible();
  await shoot(page, "limite");

  await banner.getByRole("button", { name: "Continuer avec Perso" }).click();
  const change = page.getByRole("dialog");
  await expect(change.getByRole("radio", { name: "Perso, conseillé" })).toBeChecked();
  await expect(change.getByText("Changer de compte l’arrêtera.")).toBeVisible();
  await page.waitForTimeout(SHOTS ? 700 : 0);
  await shoot(page, "changer-de-compte");
  await change.getByRole("button", { name: "Continuer avec Perso" }).click();
  await expect(change).toHaveCount(0);
  await expect(banner).toHaveCount(0);

  // La même conversation, sous l'autre compte, avec un message prêt mais pas envoyé.
  await expect(page.getByRole("log").getByText("You've hit your session limit")).toBeVisible();
  await expect(field).toHaveValue("Continue");
  // Le sous-agent fermé avec l'outil n'est plus annoncé au travail.
  await expect(page.getByText("1 sous-agent au travail")).toHaveCount(0);
  await expect(
    nav.getByRole("button", { name: /^Relire la grille des tarifs , en cours/ }),
  ).toHaveCount(0);
  await expect(nav.getByText("Perso", { exact: true })).toBeVisible();
  await expect(nav.getByRole("meter", { name: /12 % des 5 heures utilisés/ })).toBeVisible({
    timeout: 20_000,
  });
  await shoot(page, "suite");
});
