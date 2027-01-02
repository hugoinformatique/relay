import { expect, test as base, type Page } from "@playwright/test";
import type { Terminal } from "@xterm/xterm";
import { spawn, type ChildProcess } from "node:child_process";
import { once } from "node:events";
import { fileURLToPath } from "node:url";
import { ar } from "../src/lib/ar";
import { en } from "../src/lib/en";
import { fr } from "../src/lib/fr";
import type { Catalogue } from "../src/lib/text";

const ROOT = fileURLToPath(new URL("../../..", import.meta.url));
const WEB = process.env.MERJA_WEB ?? `${ROOT}/apps/desktop/dist-bridge`;

export interface Target {
  host: string;
  port: number;
  user: string;
}

export interface Vps {
  target: Target;
  /** Deuxième serveur, si le test l'a demandé. */
  second: Target | null;
  home: string;
  password: string;
}

/** Textes de l'interface pour une langue du système. */
export const catalog = (system: string): Catalogue => ({ fr, ar })[system.split("-")[0]!] ?? en;

export interface Stage {
  /** Textes que l'app montre avec la langue de ce test. */
  words: Catalogue;
  vps: Vps;
  url: string;
  /** Provoque un incident sur le VPS simulé. */
  incident: (name: string) => Promise<void>;
}

async function firstLine(child: ChildProcess, pattern: RegExp): Promise<string> {
  let text = "";
  for await (const part of child.stdout ?? []) {
    text += String(part);
    const line = text.split("\n").find((candidate) => pattern.test(candidate));
    if (line) return line;
  }
  throw new Error(`processus arrêté trop tôt : ${text}`);
}

/** Vraie interface, vrai cœur Rust, vrai agent, dans un VPS simulé propre à chaque test. */
export const test = base.extend<{
  stage: Stage;
  demo: boolean;
  bare: boolean;
  admin: boolean;
  second: boolean;
  update: string;
  notes: string;
  /** Langue du système, telle que le cœur la reçoit. */
  system: string;
}>({
  // Le pont applique la politique de contenu de l'app livrée : aucun écran ne doit s'y heurter.
  page: async ({ page }, provide) => {
    const refused: string[] = [];
    page.on("console", (message) => {
      if (message.text().includes("Content Security Policy")) refused.push(message.text());
    });
    await provide(page);
    expect(refused).toEqual([]);
  },
  demo: [false, { option: true }],
  bare: [false, { option: true }],
  admin: [false, { option: true }],
  second: [false, { option: true }],
  update: ["", { option: true }],
  notes: ["", { option: true }],
  system: ["fr-FR", { option: true }],
  stage: async ({ demo, bare, admin, second, update, notes, system }, provide) => {
    const given = Object.entries({ demo, bare, admin, second }).flatMap(([name, on]) =>
      on ? [`--${name}`] : [],
    );
    const core = spawn(
      `${ROOT}/target/debug/examples/bridge`,
      ["--port", "0", "--web", WEB, ...given],
      {
        stdio: ["ignore", "pipe", "inherit"],
        env: {
          ...process.env,
          MERJA_LOCALE: system,
          // Une démonstration regardée dans une autre langue la parle elle aussi.
          ...(demo && /^(en|ar)/.test(system) && { MERJA_DEMO_LANGUAGE: system.slice(0, 2) }),
          ...(update && { MERJA_DEMO_UPDATE: update }),
          ...(notes && { MERJA_DEMO_NOTES: notes }),
        },
      },
    );
    const { url, ...vps } = JSON.parse(await firstLine(core, /^\{/)) as Vps & { url: string };
    await provide({
      words: catalog(system),
      vps,
      url,
      incident: async (name) => {
        const response = await fetch(`${url}/demo/${name}`, { method: "POST" });
        if (!response.ok) throw new Error(`incident inconnu : ${name}`);
      },
    });
    core.kill();
    await once(core, "exit");
  },
});

/** Attend un texte dans le terminal visible. */
export async function expectScreen(page: Page, text: string, timeout = 15_000): Promise<void> {
  const read = () =>
    page.evaluate(() => {
      const hosts = document.querySelectorAll<HTMLElement & { terminal?: Terminal }>(
        "[data-shown]",
      );
      const host = [...hosts].find((element) => getComputedStyle(element).visibility === "visible");
      const buffer = host?.terminal?.buffer.active;
      return Array.from({ length: buffer?.length ?? 0 }, (_, row) =>
        buffer?.getLine(row)?.translateToString(true),
      ).join("\n");
    });
  await expect.poll(read, { timeout }).toContain(text);
}

type Until = "login" | "network" | "agent" | "secure" | "tools" | "verify" | "done";

/** Mène la configuration jusqu'à l'étape demandée. */
export async function setup(page: Page, { url, vps, words }: Stage, until: Until): Promise<void> {
  await page.goto(url);
  await configure(page, vps.target, vps.password, until, words);
}

/** La même chose, depuis le choix de la machine. */
export async function configure(
  page: Page,
  target: Target,
  password: string,
  until: Until = "done",
  words: Catalogue = fr,
): Promise<void> {
  const { place, server, login, network } = words.setup;
  await page.getByRole("button", { name: new RegExp(`^${place.vps.title}`) }).click();
  await page.getByLabel(server.host).fill(target.host);
  await page.getByLabel(server.port).fill(`${target.port}`);
  await page.getByLabel(server.user).fill(target.user);
  await page.getByRole("button", { name: server.connect }).click();
  await page.getByLabel(login.password, { exact: true }).last().waitFor();
  if (until === "login") return;
  await page.locator("input[type=password]").fill(password);
  await page.getByRole("button", { name: login.submit }).click();
  await page.getByRole("button", { name: network.continueTunnel }).waitFor();
  if (until !== "network") await finish(page, until, words);
}

/** Reprend au choix du réseau. */
export async function finish(
  page: Page,
  until: Until = "done",
  words: Catalogue = fr,
): Promise<void> {
  const { common, shell, security, setup } = words;
  await page.getByRole("button", { name: setup.network.continueTunnel }).click();
  const install = page.getByRole("button", { name: setup.agent.submit });
  await install.waitFor();
  if (until === "agent") return;
  await install.click();
  // Quelques secondes d'habitude, bien plus sur une machine chargée.
  const next = page.getByRole("button", { name: common.continue, exact: true });
  await next.click({ timeout: 60_000 });
  await page.getByRole("heading", { name: setup.secure.title }).waitFor();
  const later = page.getByRole("button", {
    name: new RegExp(`^(${setup.secure.later}|${common.continue})$`),
  });
  await page.getByText(security.measures.firewall.label, { exact: true }).waitFor();
  if (until === "secure") return;
  await later.click();
  // L'étape précédente a elle aussi un bouton « Continuer », encore là pendant la transition.
  await page.getByRole("heading", { name: setup.tools.title }).waitFor();
  const skip = page.getByRole("button", {
    name: new RegExp(`^(${setup.tools.skip}|${common.continue})$`),
  });
  await skip.waitFor();
  if (until === "tools") return;
  await skip.click();
  const verify = page.getByRole("button", { name: setup.verify.submit });
  await verify.waitFor();
  if (until === "verify") return;
  await verify.click();
  await page.getByRole("button", { name: setup.verify.finish }).click();
  await page.getByRole("navigation", { name: shell.nav.label }).waitFor();
}

const SHOTS = process.env.MERJA_SHOTS;

/** Captures à la demande : `MERJA_SHOTS=dossier`. */
export async function shoot(page: Page, name: string): Promise<void> {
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

/** Passe par le cœur, comme le ferait l'interface. */
export async function core(page: Page, name: string, args: object): Promise<unknown> {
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
