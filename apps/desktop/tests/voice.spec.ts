import { expect, type Page } from "@playwright/test";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { setup, shoot, test } from "./app";

test.use({
  demo: true,
  permissions: ["microphone"],
  launchOptions: async ({ launchOptions }, provide) =>
    // Le micro du navigateur de test émet un bip par seconde.
    provide({
      ...launchOptions,
      args: ["--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream"],
    }),
});

/** Un Whisper personnel, à l'adresse qu'un vrai aurait sur le serveur. */
async function whisper() {
  const heard: Buffer[] = [];
  const answer = { status: 200, text: "relance les tests du samedi" };
  const server = createServer((request, response) => {
    const parts: Buffer[] = [];
    request.on("data", (part: Buffer) => parts.push(part));
    request.on("end", () => {
      const known = request.url === "/v1/audio/transcriptions";
      if (known) heard.push(Buffer.concat(parts));
      response.writeHead(known ? answer.status : 404, { "content-type": "application/json" });
      response.end(JSON.stringify({ text: answer.text }));
    });
  });
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  const { port } = server.address() as AddressInfo;
  return { url: `http://127.0.0.1:${port}`, heard, answer, close: () => server.close() };
}

const field = (page: Page) => page.getByRole("textbox", { name: /^Message à/ });
const mic = (page: Page) => page.getByRole("button", { name: "Dicter", exact: true });
const end = (page: Page) => page.getByRole("button", { name: "Terminer la dictée" });

test("la voix rejoint le brouillon, par un service au choix", async ({ page, stage }) => {
  const service = await whisper();
  await setup(page, stage, "done");
  const nav = page.getByRole("navigation", { name: "Navigation" });
  await nav.getByRole("button", { name: "Nouvelle session dans atelier-velo" }).click();
  await page.getByRole("menuitem", { name: "Claude Code" }).click();
  await expect(field(page)).toBeFocused({ timeout: 15_000 });

  // Sans service, le bouton mène à son choix. L'adresse est essayée avant d'être gardée.
  await mic(page).click();
  const choice = page.getByRole("dialog", { name: "Dictée" });
  await expect(choice.getByRole("radio", { name: "OpenAI" })).toBeChecked();
  await shoot(page, "dictee-1-openai");
  await choice.getByRole("button", { name: "Essayer et enregistrer" }).click();
  await expect(choice).toContainText("Ce service demande une clé");
  await choice.getByRole("radio", { name: "Mon serveur" }).click();
  await choice.getByLabel("Adresse").fill("http://127.0.0.1:9");
  await choice.getByRole("button", { name: "Essayer et enregistrer" }).click();
  await expect(choice).toContainText("Le service de dictée ne répond pas");
  await shoot(page, "dictee-2-echec");
  await choice.getByLabel("Adresse").fill(service.url);
  await choice.getByRole("button", { name: "Essayer et enregistrer" }).click();
  await expect(choice).toHaveCount(0);

  // Le texte arrive au curseur, dans le brouillon, et ne part pas.
  await field(page).fill("Bonjour , merci");
  await field(page).press("Home");
  for (let step = 0; step < 7; step++) await field(page).press("ArrowRight");
  await mic(page).click();
  await expect(end(page)).toBeFocused();
  await page.waitForTimeout(2500);
  await shoot(page, "dictee-3-onde");
  await page.keyboard.press("Enter");
  await expect(field(page)).toHaveValue("Bonjour relance les tests du samedi , merci");
  await expect(field(page)).toBeFocused();
  const [, said] = service.heard;
  expect(said?.includes("RIFF")).toBe(true);
  // Plus de deux secondes à 16 kHz, sur 16 bits.
  expect(said?.length).toBeGreaterThan(64_000);

  // Échap abandonne, sans rien envoyer.
  await page.keyboard.press("Control+Shift+D");
  await expect(end(page)).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(field(page)).toBeFocused();
  expect(service.heard).toHaveLength(2);

  // Une panne garde l'enregistrement.
  await field(page).fill("");
  service.answer.status = 500;
  await mic(page).click();
  await page.waitForTimeout(1500);
  await end(page).click();
  await expect(page.getByText("Le service de dictée a échoué")).toBeVisible();
  await shoot(page, "dictee-4-panne");
  service.answer.status = 200;
  await page.getByRole("button", { name: "Réessayer" }).click();
  await expect(field(page)).toHaveValue("relance les tests du samedi");

  // Le réglage se relit, puis s'oublie.
  await nav.getByRole("button", { name: "Réglages" }).click();
  const setting = page
    .locator("section")
    .filter({ has: page.getByRole("heading", { name: "Dictée" }) });
  await setting.scrollIntoViewIfNeeded();
  await expect(setting).toContainText("Mon serveur, français");
  await shoot(page, "dictee-5-reglage");
  await setting.getByRole("button", { name: "Modifier" }).click();
  await choice.getByRole("button", { name: "Oublier ce service" }).click();
  await expect(setting).toContainText("Aucun service choisi");
  service.close();
});
