import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { setup, test } from "./app";

// Images du site, refaites à la demande : SITE_SHOTS=dossier SITE_FONTS=site/node_modules npx playwright test site
const OUT = process.env.SITE_SHOTS;
test.skip(!OUT, "captures à la demande : SITE_SHOTS=dossier npx playwright test site");
// L’app refuse toute police venue d’ailleurs : la règle est levée pour ces captures seulement.
test.use({ demo: true, bypassCSP: true, viewport: { width: 1180, height: 740 } });

/** Un Mac affiche San Francisco, absente de Linux : ces deux polices libres en sont proches. */
function fonts() {
  const file = (name: string) =>
    readFileSync(`${process.env.SITE_FONTS}/@fontsource-variable/${name}`).toString("base64");
  const face = (family: string, name: string) =>
    `@font-face{font-family:"${family}";font-weight:100 900;src:url(data:font/woff2;base64,${file(name)}) format("woff2")}`;
  return [
    face("Capture", "inter/files/inter-latin-standard-normal.woff2"),
    face("Capture Mono", "geist-mono/files/geist-mono-latin-wght-normal.woff2"),
    'html:root{--font:"Capture",sans-serif;--mono:"Capture Mono",monospace}',
  ].join("");
}

async function prepare(page: Page) {
  await page.addInitScript((css) => {
    // Une densité d'écran seulement simulée fausse le rendu WebGL du terminal : il passe par le DOM.
    const prototype = HTMLCanvasElement.prototype;
    const { value } = Object.getOwnPropertyDescriptor(prototype, "getContext") as {
      value: (...args: unknown[]) => unknown;
    };
    Object.defineProperty(prototype, "getContext", {
      value: function (this: HTMLCanvasElement, ...args: unknown[]) {
        return String(args[0]).startsWith("webgl") ? null : value.apply(this, args);
      },
    });
    document.addEventListener("DOMContentLoaded", () => {
      const style = document.createElement("style");
      style.textContent = css;
      document.head.append(style);
      void document.fonts.load('400 14px "Capture"');
      void document.fonts.load('400 14px "Capture Mono"');
    });
  }, fonts());
}

async function rename(page: Page) {
  const nav = page.getByRole("navigation", { name: "Navigation" });
  await nav.getByRole("button", { name: "Réglages" }).click();
  await page.getByLabel("Nom affiché").fill("mon-serveur");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(nav.getByText("mon-serveur")).toBeVisible();
  return nav;
}

async function session(page: Page, project: string) {
  const nav = page.getByRole("navigation", { name: "Navigation" });
  await nav.getByRole("button", { name: project, exact: false }).first().click();
  await page.getByRole("button", { name: "Nouvelle session", exact: true }).first().click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("radio", { name: "Claude Code" }).click();
  await dialog.getByRole("radio", { name: "Mode chat" }).click();
  await dialog.getByRole("button", { name: "Ouvrir la session" }).click();
  await page.getByRole("textbox").first().waitFor();
}

/** Le faux agent répond d'un coup : la suite de la conversation est masquée pour montrer son début. */
async function evening(page: Page) {
  await page.evaluate(() => {
    const hide = (node: Element | null | undefined) => {
      if (!(node instanceof HTMLElement)) return;
      node.dataset.soir = "";
      node.style.display = "none";
    };
    const text = (root: Element, start: string) =>
      [...root.querySelectorAll<HTMLElement>("*")]
        .filter((node) => node.textContent?.trim().startsWith(start))
        .at(-1);
    const log = document.querySelector('[role="log"]');
    const nav = document.querySelector("nav");
    if (!log || !nav) return;
    let first = text(log, "Je lis les horaires");
    while (first && first !== log) {
      for (let next = first.nextElementSibling; next; next = next.nextElementSibling) hide(next);
      first = first.parentElement ?? undefined;
    }
    hide(text(nav, "Relire les horaires")?.closest("ul, ol"));
    hide(
      text(document.body, "1 sous-agent au travail")?.closest("button") ??
        text(document.body, "1 sous-agent au travail"),
    );
  });
  await page.waitForTimeout(700);
}

async function morning(page: Page) {
  await page.evaluate(() => {
    document.querySelectorAll<HTMLElement>("[data-soir]").forEach((node) => {
      node.style.display = "";
    });
  });
}

/** Le faux agent met 28 s ; la démonstration du site le fait travailler de 22:40 à 04:51. */
async function wholeNight(page: Page) {
  const changed = await page.evaluate(() => {
    const walker = document.createTreeWalker(
      document.querySelector('[role="log"]') ?? document.body,
      NodeFilter.SHOW_TEXT,
    );
    let count = 0;
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const next = node.nodeValue?.replace(/\b28 s\b/, "6 h 11");
      if (next && next !== node.nodeValue) {
        node.nodeValue = next;
        count++;
      }
    }
    return count;
  });
  expect(changed).toBe(1);
}

async function both(page: Page, name: string) {
  for (const colorScheme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme });
    await page.waitForTimeout(500);
    await page.screenshot({ path: `${OUT}/${name}-${colorScheme}.png` });
  }
}

test.describe("fenêtres", () => {
  test.use({ deviceScaleFactor: 2 });

  test("conversation, terminal, consommation", async ({ page, stage }) => {
    test.setTimeout(120_000);
    await prepare(page);
    await setup(page, stage, "done");
    const nav = await rename(page);
    await nav.getByRole("button", { name: "Consommation", exact: true }).click();
    await expect(page.getByRole("meter").first()).toBeVisible();
    await both(page, "consommation");
    // Le soir, l'agent commence à peine ; au matin, il a avancé.
    await page.emulateMedia({ colorScheme: "dark" });
    await session(page, "atelier-velo");
    await page.waitForTimeout(8000);
    await evening(page);
    await page.screenshot({ path: `${OUT}/soir.png` });
    await morning(page);
    await wholeNight(page);
    await both(page, "chat");
    await page.getByRole("radio", { name: "Mode terminal" }).click();
    await page.waitForTimeout(1500);
    await both(page, "terminal");
  });
});

test.describe("détails", () => {
  test.use({ deviceScaleFactor: 4 });

  test("sous-agents, branches, question", async ({ page, stage }) => {
    test.setTimeout(120_000);
    await prepare(page);
    await setup(page, stage, "done");
    await rename(page);
    await session(page, "atelier-velo");
    await page.waitForTimeout(8000);
    await both(page, "detail");
    await session(page, "facturation");
    await page.waitForTimeout(1500);
    await page.getByRole("textbox").last().fill("question");
    await page.keyboard.press("Enter");
    const card = page.getByRole("group", { name: "Quels créneaux proposer le samedi ?" });
    await expect(card).toBeVisible();
    await page.waitForTimeout(800);
    await both(page, "question");
  });
});

/** Pour les téléphones : la même session dans une fenêtre étroite, sans les panneaux, pour un texte lisible. */
test.describe("téléphone", () => {
  test.use({ deviceScaleFactor: 3 });

  test("conversation, terminal et question en étroit", async ({ page, stage }) => {
    test.setTimeout(120_000);
    await prepare(page);
    await setup(page, stage, "done");
    const nav = await rename(page);
    await page.setViewportSize({ width: 650, height: 700 });
    await page.emulateMedia({ colorScheme: "light" });
    await nav.getByRole("button", { name: "Consommation", exact: true }).click();
    await expect(page.getByRole("meter").first()).toBeVisible();
    await page.waitForTimeout(800);
    await page.screenshot({ path: `${OUT}/etroit-consommation.png` });
    await page.setViewportSize({ width: 1180, height: 740 });
    await session(page, "atelier-velo");
    await page.waitForTimeout(8000);
    await page.setViewportSize({ width: 650, height: 700 });
    await page.emulateMedia({ colorScheme: "dark" });
    await evening(page);
    await page.screenshot({ path: `${OUT}/etroit-soir.png` });
    await morning(page);
    await wholeNight(page);
    await page.emulateMedia({ colorScheme: "light" });
    await page.waitForTimeout(500);
    const log = page.getByRole("log");
    // Le travail de la nuit d'abord : la conversation est remontée jusqu'à la première demande.
    await log.getByText("Ajoute les créneaux du samedi").scrollIntoViewIfNeeded();
    await page.waitForTimeout(500);
    await page.screenshot({ path: `${OUT}/etroit-chat.png` });
    await page.getByRole("radio", { name: "Mode terminal" }).click();
    await page.waitForTimeout(1500);
    await page.screenshot({ path: `${OUT}/etroit-terminal.png` });
    await page.emulateMedia({ colorScheme: "dark" });
    await session(page, "facturation");
    await page.waitForTimeout(1500);
    await page.getByRole("textbox").last().fill("question");
    await page.keyboard.press("Enter");
    await expect(
      page.getByRole("group", { name: "Quels créneaux proposer le samedi ?" }),
    ).toBeVisible();
    await page.waitForTimeout(800);
    await page.screenshot({ path: `${OUT}/etroit-question.png` });
  });
});
