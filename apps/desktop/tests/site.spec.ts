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

/** Le faux agent met 28 s ; sur le site, il a travaillé la moitié d'une nuit. */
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

/** La même session en clair, puis en sombre : la nuit tombe sur la fenêtre quand la page défile. */
async function both(page: Page, prefix: string) {
  for (const [name, colorScheme] of [
    ["jour", "light"],
    ["nuit", "dark"],
  ] as const) {
    await page.emulateMedia({ colorScheme });
    await page.waitForTimeout(500);
    await page.screenshot({ path: `${OUT}/${prefix}${name}.png` });
  }
}

test.describe("fenêtre", () => {
  test.use({ deviceScaleFactor: 2 });

  test("conversation", async ({ page, stage }) => {
    await prepare(page);
    await setup(page, stage, "done");
    await rename(page);
    await session(page, "atelier-velo");
    await page.waitForTimeout(8000);
    await wholeNight(page);
    await both(page, "");
  });
});

/** Pour les téléphones : la même session dans une fenêtre étroite, pour un texte lisible. */
test.describe("téléphone", () => {
  test.use({ deviceScaleFactor: 3 });

  test("conversation en étroit", async ({ page, stage }) => {
    await prepare(page);
    await setup(page, stage, "done");
    await rename(page);
    await session(page, "atelier-velo");
    await page.waitForTimeout(8000);
    await page.setViewportSize({ width: 650, height: 700 });
    await wholeNight(page);
    await page.getByRole("log").getByText("Ajoute les créneaux du samedi").scrollIntoViewIfNeeded();
    await page.waitForTimeout(500);
    await both(page, "etroit-");
  });
});
