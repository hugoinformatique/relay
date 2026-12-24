import { setup, test } from "./app";

const OUT = process.env.SHOTS;
test.skip(!OUT, "captures à la demande : SHOTS=dossier npx playwright test shots");

for (const scheme of ["light", "dark"] as const) {
  test(`configuration ${scheme}`, async ({ page, stage }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const shot = (name: string) => page.screenshot({ path: `${OUT}/${scheme}-${name}.png` });
    await page.goto(stage.url);
    await page.getByRole("button", { name: /^Sur un VPS/ }).waitFor();
    await shot("0-machine");
    await page.getByRole("button", { name: /^Sur un VPS/ }).click();
    await page.getByRole("button", { name: "Continuer" }).waitFor();
    await shot("1-serveur");
    await setup(page, stage, "login");
    await shot("2-identite");
    await page.locator("input[type=password]").fill("faux");
    await page.getByRole("button", { name: "Se connecter" }).click();
    await page.getByRole("alert").waitFor();
    await shot("3-refus");
    await setup(page, stage, "network");
    await page.waitForTimeout(700);
    await shot("4-reseau");
    await page.getByRole("button", { name: "Continuer avec SSH" }).click();
    await page.getByText("Voir les commandes exactes").click();
    await page.waitForTimeout(700);
    await shot("5-agent");
    await page.getByText("Voir les commandes exactes").click();
    await page.getByRole("button", { name: "Installer l’agent" }).click();
    await page.getByRole("button", { name: "Continuer", exact: true }).waitFor();
    await shot("6-agent-installe");
    await page.getByRole("button", { name: "Continuer", exact: true }).click();
    await page.getByRole("heading", { name: "Protégez votre serveur" }).waitFor();
    await page.getByText("Pare-feu", { exact: true }).waitFor();
    await page.waitForTimeout(700);
    await shot("6b-securite");
    await page.getByRole("button", { name: /^(Plus tard|Continuer)$/ }).click();
    await page.getByText("Claude Code").waitFor();
    await page.waitForTimeout(700);
    await shot("7-outils");
    await page.getByRole("button", { name: "Passer cette étape" }).click();
    await page.getByRole("button", { name: "Lancer la vérification" }).click();
    await page.waitForTimeout(2500);
    await shot("8-verification");
    await page.getByRole("button", { name: "Ouvrir Relay" }).waitFor();
    await page.waitForTimeout(700);
    await shot("9-pret");
  });
}
