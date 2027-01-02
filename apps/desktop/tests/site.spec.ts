import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { setup, test } from "./app";
import { demo, serverName, system, words } from "./shots";

// Images du site, refaites à la demande : SITE_SHOTS=dossier SITE_FONTS=site/node_modules npx playwright test site
const OUT = process.env.SITE_SHOTS;
test.skip(!OUT, "captures à la demande : SITE_SHOTS=dossier npx playwright test site");
// L’app refuse toute police venue d’ailleurs : la règle est levée pour ces captures seulement.
test.use({
  demo: true,
  system,
  locale: system,
  bypassCSP: true,
  viewport: { width: 1180, height: 740 },
});

/** Un Mac affiche San Francisco, absente de Linux : ces deux polices libres en sont proches. */
function fonts() {
  const file = (name: string) =>
    readFileSync(`${process.env.SITE_FONTS}/@fontsource-variable/${name}`).toString("base64");
  const face = (family: string, name: string) =>
    `@font-face{font-family:"${family}";font-weight:100 900;src:url(data:font/woff2;base64,${file(name)}) format("woff2")}`;
  return [
    face("Capture", "inter/files/inter-latin-standard-normal.woff2"),
    // L'arabe de San Francisco n'a pas d'équivalent libre : celui-ci en a la sobriété.
    system.startsWith("ar") &&
      face("Capture Arabe", "noto-sans-arabic/files/noto-sans-arabic-arabic-wght-normal.woff2"),
    face("Capture Mono", "geist-mono/files/geist-mono-latin-wght-normal.woff2"),
    'html:root{--font:"Capture","Capture Arabe",sans-serif;--mono:"Capture Mono",monospace}',
  ]
    .filter(Boolean)
    .join("");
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
  const { shell } = words;
  const nav = page.getByRole("navigation", { name: shell.nav.label });
  await nav.getByRole("button", { name: shell.nav.settings }).click();
  await page.getByLabel(shell.settings.serverName).fill(serverName);
  await page.getByRole("button", { name: shell.session.save }).click();
  await expect(nav.getByText(serverName)).toBeVisible();
  return nav;
}

async function session(page: Page, project: string) {
  const { shell } = words;
  const nav = page.getByRole("navigation", { name: shell.nav.label });
  await nav.getByRole("button", { name: project, exact: false }).first().click();
  await page.getByRole("button", { name: shell.session.new, exact: true }).first().click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("radio", { name: "Claude Code" }).click();
  await dialog.getByRole("radio", { name: shell.session.modes.chat }).click();
  await dialog.getByRole("button", { name: shell.session.open }).click();
  await page.getByRole("textbox").first().waitFor();
}

/** Le faux agent met 28 s ; sur le site, il a travaillé la moitié d'une nuit. */
async function wholeNight(page: Page) {
  const { format } = words;
  const night = system === "fr-FR" ? "6 h 11" : format.hoursMinutes(6, "11");
  const spent = [format.seconds(28), night] as const;
  const changed = await page.evaluate(([spent, night]) => {
    const walker = document.createTreeWalker(
      document.querySelector('[role="log"]') ?? document.body,
      NodeFilter.SHOW_TEXT,
    );
    let count = 0;
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      // Pas de « \b » : il ne connaît que les lettres latines.
      const whole = new RegExp(`(?<![\\p{L}\\d])${spent}(?![\\p{L}\\d])`, "u");
      const next = node.nodeValue?.replace(whole, night);
      if (next && next !== node.nodeValue) {
        node.nodeValue = next;
        count++;
      }
    }
    return count;
  }, spent);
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
    const asked = demo("Ajoute les créneaux du samedi au formulaire de réservation");
    await wholeNight(page);
    await page.getByRole("log").getByText(asked).scrollIntoViewIfNeeded();
    await page.waitForTimeout(500);
    await both(page, "etroit-");
  });
});
