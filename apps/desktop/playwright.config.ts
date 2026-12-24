import { chromium, defineConfig } from "@playwright/test";
import { existsSync, globSync } from "node:fs";
import { homedir } from "node:os";

/** Navigateur de cette version de Playwright, sinon le plus récent déjà présent sur la machine. */
function browser(): string | undefined {
  if (existsSync(chromium.executablePath())) return undefined;
  const pattern = `${homedir()}/.cache/ms-playwright/chromium-*/chrome-linux*/chrome`;
  return globSync(pattern).sort().at(-1);
}

export default defineConfig({
  testDir: "tests",
  timeout: 90_000,
  expect: { timeout: 15_000 },
  fullyParallel: true,
  // Chaque test lance son propre VPS simulé. Les machines de GitHub n'ont que deux cœurs.
  workers: process.env.CI ? 2 : 3,
  reporter: "line",
  use: {
    actionTimeout: 15_000,
    viewport: { width: 1180, height: 760 },
    locale: "fr-FR",
    trace: "retain-on-failure",
    launchOptions: { executablePath: browser() },
  },
});
