import { expect, type Page } from "@playwright/test";
import { setup, test } from "./app";

const OUT = process.env.SHOTS;
const FRENCH =
  /[éèêàâçùûôî«»]|\b(le|les|une|des|est|sont|pas|pour|avec|dans|votre|vos|cette|qui|aucune?|sans)\b/i;

/** Ce que la page montre ou dit à un lecteur d'écran. */
const words = (page: Page) =>
  page.evaluate(() => {
    const named = [...document.querySelectorAll("[aria-label],[title],[placeholder]")];
    const labels = named.flatMap((one) =>
      ["aria-label", "title", "placeholder"].map((name) => one.getAttribute(name) ?? ""),
    );
    return (
      [...document.body.innerText.split("\n"), ...labels]
        .map((line) => line.trim())
        // Le nom de l'ordinateur vient du pont, celui de la langue s'écrit toujours dans la sienne.
        .filter((line) => line && !["MacBook de démonstration", "Français"].includes(line))
    );
  });

const shot = async (page: Page, name: string) => {
  if (!OUT) return;
  await page.waitForTimeout(700);
  await page.screenshot({ path: `${OUT}/${name}.png` });
};

test.describe("système en allemand", () => {
  test.use({ system: "de-DE", locale: "de-DE" });

  test("la configuration s’ouvre en anglais, sans un mot de français", async ({ page, stage }) => {
    const clean = async (name: string) => {
      await shot(page, name);
      expect((await words(page)).filter((line) => FRENCH.test(line))).toEqual([]);
    };
    await page.goto(stage.url);
    await expect(page.locator("html")).toHaveAttribute("lang", "en");
    await page.getByRole("button", { name: /^On a VPS/ }).waitFor();
    await clean("en-0-place");
    await page.getByRole("button", { name: /^I don’t know/ }).click();
    await page.getByRole("heading", { level: 1 }).waitFor();
    await clean("en-1-choose");
    await page.goto(stage.url);
    await page.getByRole("button", { name: /^On a VPS/ }).click();
    await page.getByRole("button", { name: "Continue" }).waitFor();
    await clean("en-2-server");
  });
});

test.describe("système en arabe", () => {
  test.use({ demo: true, system: "ar-EG", locale: "ar-EG" });

  test("tout se lit de droite à gauche, sauf le code", async ({ page, stage }) => {
    const { shell, review } = stage.words;
    const clean = async (name: string) => {
      await shot(page, name);
      expect((await words(page)).filter((line) => FRENCH.test(line))).toEqual([]);
    };
    await page.goto(stage.url);
    await expect(page.locator("html")).toHaveAttribute("dir", "rtl");
    await page.getByRole("heading", { level: 1 }).waitFor();
    await clean("ar-0-place");
    await setup(page, stage, "done");

    const nav = page.getByRole("navigation", { name: shell.nav.label });
    const width = page.viewportSize()!.width;
    expect((await nav.boundingBox())!.x).toBeGreaterThan(width / 2);
    await nav.getByRole("button", { name: shell.nav.settings }).click();
    await clean("ar-1-settings");

    await nav.getByRole("button", { name: "atelier-velo" }).first().click();
    await page.getByRole("button", { name: shell.session.new, exact: true }).first().click();
    const dialog = page.getByRole("dialog");
    await dialog.getByRole("radio", { name: "Claude Code" }).click();
    await dialog.getByRole("radio", { name: shell.session.modes.chat }).click();
    await dialog.getByRole("button", { name: shell.session.open }).click();
    const log = page.getByRole("log");
    await expect(log.locator("ul").first()).toHaveCSS("direction", "rtl");
    await clean("ar-2-chat");

    await page.getByRole("button", { name: review.open }).first().click();
    const code = page.locator("figure pre").first();
    await expect(code).toHaveCSS("direction", "ltr");
    await expect(code).toHaveCSS("text-align", "left");
  });
});

test.describe("système en français", () => {
  test.use({ demo: true });

  test("changer de langue garde le message en cours et se retient", async ({ page, stage }) => {
    await setup(page, stage, "done");
    const nav = page.getByRole("navigation", { name: "Navigation" });
    await nav.getByRole("button", { name: "Nouvelle session dans atelier-velo" }).click();
    await page.getByRole("menuitem", { name: "Claude Code" }).click();
    await page
      .getByRole("textbox", { name: "Message à Claude Code" })
      .fill("Un brouillon à garder");

    await page.keyboard.press("Control+Shift+,");
    await page.getByRole("radio", { name: "English" }).click();
    await expect(page.locator("html")).toHaveAttribute("lang", "en");
    await expect(page.getByRole("heading", { level: 1, name: "Settings" })).toBeVisible();
    await shot(page, "en-settings");

    await page.getByRole("tab").first().click();
    await expect(page.getByRole("textbox", { name: "Message to Claude Code" })).toHaveValue(
      "Un brouillon à garder",
    );

    await page.reload();
    await expect(page.locator("html")).toHaveAttribute("lang", "en");
  });
});
