import { expect, type Page } from "@playwright/test";
import { setup, test } from "./app";

test.use({ demo: true });

const SHOTS = process.env.RELAY_SHOTS;

/** Passe par le cœur, comme le ferait l'interface. */
async function core(page: Page, name: string, args: object): Promise<unknown> {
  return page.evaluate(
    async ([name, args]) => {
      const response = await fetch(`/call/${name}`, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify(args),
      });
      return response.json() as Promise<unknown>;
    },
    [name, args] as const,
  );
}

async function shoot(page: Page, name: string) {
  if (!SHOTS) return;
  for (const width of [1180, 760]) {
    // Assez haut pour voir l'écran entier : la page défile dans son propre cadre.
    await page.setViewportSize({ width, height: name.startsWith("usage") ? 1500 : 860 });
    for (const colorScheme of ["light", "dark"] as const) {
      await page.emulateMedia({ colorScheme });
      await page.screenshot({ path: `${SHOTS}/${name}-${width}-${colorScheme}.png` });
    }
  }
  await page.emulateMedia({ colorScheme: "light" });
  await page.setViewportSize({ width: 1180, height: 760 });
}

/** La largeur utile est celle du panneau : on rétrécit la fenêtre jusqu'à ce qu'il fasse 500 px. */
async function noOverflow(page: Page) {
  const frame = page.getByRole("main").locator("h1").locator("xpath=../../..");
  const panel = await frame.evaluate((element) => element.clientWidth);
  await page.setViewportSize({ width: 1180 - (panel - 500), height: 800 });
  const spill = await frame.evaluate((element) => {
    const limit = element.getBoundingClientRect().right;
    return [...element.querySelectorAll("*")]
      .filter((child) => child.getBoundingClientRect().right > limit + 1)
      .map((child) => `${child.tagName} ${child.textContent?.slice(0, 40)}`);
  });
  if (SHOTS) {
    const name = await page.getByRole("main").locator("h1").textContent();
    await page.screenshot({ path: `${SHOTS}/etroit-${name}.png` });
  }
  expect(spill).toEqual([]);
  await page.setViewportSize({ width: 1180, height: 760 });
}

test("consommation : limites, jetons par jour et session en cours", async ({ page, stage }) => {
  await setup(page, stage, "done");
  const state = (await core(page, "state", {})) as { servers: { id: string }[] };
  await core(page, "api", {
    server: state.servers[0]?.id,
    method: "POST",
    path: "/v1/sessions",
    body: { kind: "claude", name: "Créneaux du samedi", cwd: "~/projets/atelier-velo" },
  });

  // L'agent ne relit la consommation qu'à la demande, au plus toutes les dix secondes.
  await page.waitForTimeout(11_000);
  await page.getByRole("button", { name: "Consommation" }).click();
  await expect(page.getByRole("heading", { name: "Consommation" })).toBeVisible();
  await expect(page.getByRole("meter", { name: "Claude Code, fenêtre de 5 heures" })).toBeVisible();
  await expect(page.getByText("Limite presque atteinte")).toBeVisible();
  // Un réglage coûteux est signalé, puis retiré d'un clic.
  await expect(page.getByText("Vos conversations sont longues")).toBeVisible();
  const costly = page.getByRole("listitem").filter({ hasText: "ne sont plus résumées" });
  await expect(costly).toContainText("~/.claude/settings.json");
  await costly.getByRole("button", { name: "Rétablir" }).click();
  await expect(costly).toHaveCount(0);
  await expect(page.getByText("Les prochaines sessions en profiteront")).toBeVisible();
  await expect(page.getByRole("heading", { name: "Créneaux du samedi" })).toBeVisible({
    timeout: 30_000,
  });

  await expect(page.getByText("1,27 $")).toBeVisible({ timeout: 45_000 });

  const bars = page.getByRole("group", { name: /Tokens par jour/ }).getByRole("button");
  await expect(bars).toHaveCount(7);
  await bars.last().focus();
  await page.keyboard.press("ArrowLeft");
  await expect(bars.nth(5)).toBeFocused();
  await shoot(page, "usage");
  await page.getByRole("radio", { name: "30 jours" }).click();
  await expect(bars).toHaveCount(30);
  await bars.nth(20).hover();
  await shoot(page, "usage-30");
  await noOverflow(page);

  await stage.incident("kill-agent");
  await expect(page.getByText("Ces chiffres datent de la dernière connexion")).toBeVisible({
    timeout: 30_000,
  });
  await expect(page.getByRole("meter").first()).toBeVisible();
});

test("MCP et consignes en lecture seule", async ({ page, stage }) => {
  await setup(page, stage, "done");
  await page.getByRole("button", { name: "MCP et consignes" }).click();

  await page.getByText("agenda-atelier").click();
  await expect(page.getByText("AGENDA_TOKEN")).toBeVisible();
  await expect(page.getByText("exemple", { exact: true })).toHaveCount(0);
  await expect(page.getByText("Un fichier n’a pas pu être lu")).toBeVisible();
  await shoot(page, "mcp");
  await noOverflow(page);

  await page.getByRole("radio", { name: /^Consignes/ }).click();
  await expect(page.getByText("Ne jamais écrire sur la branche principale")).toBeVisible();
  await shoot(page, "consignes");

  await page.setViewportSize({ width: 760, height: 760 });
  await page
    .getByRole("button", { name: /AGENTS\.md/ })
    .first()
    .click();
  await expect(page.getByRole("button", { name: "Revenir à la liste" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: /AGENTS\.md/ }).first()).toBeFocused();
  await noOverflow(page);

  await page.getByRole("combobox", { name: "Projet affiché" }).selectOption({
    label: "facturation",
  });
  await expect(page.getByRole("button", { name: /projet facturation/ })).toBeVisible();
  await expect(page.getByRole("button", { name: /projet atelier-velo/ })).toHaveCount(0);
});
