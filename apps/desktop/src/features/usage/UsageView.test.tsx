import { QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Schemas } from "@/lib/api";
import { client, handle } from "@/lib/server";
import { setTransport, type Transport } from "@/lib/transport";
import { lastDays, level, totalOf } from "./data";
import { readingOf } from "./habits";
import { UsageView } from "./UsageView";

const NOW = Date.now();
const today = lastDays(1, [], NOW)[0] ?? "";
const tokens = { input: 1000, output: 2000, cache_read: 3000, cache_write: 4000 };

const claude: Schemas["AccountUsage"] = {
  account_id: "claude",
  tool: "claude",
  tokens,
  daily: [{ date: today, tokens }],
  rate_limits: null,
};
const codex: Schemas["AccountUsage"] = {
  account_id: "codex",
  tool: "codex",
  daily: [],
  rate_limits: {
    source: "transcript",
    observed_at_ms: NOW - 3_600_000,
    limits: [
      { window_minutes: 300, used_percent: 70, resets_at_ms: NOW - 1000 },
      { window_minutes: 10_080, used_percent: 96, resets_at_ms: NOW + 86_400_000 },
    ],
  },
};

const fixed = vi.fn();

function serve(
  usage: Schemas["Usage"],
  projects: unknown[] = [],
  findings: Schemas["Finding"][] = [],
) {
  const replies: Record<string, unknown> = {
    "/v1/usage?days=30": usage,
    "/v1/accounts": { accounts: [], detected: [] },
    "/v1/sessions": [],
    "/v1/projects": projects,
    "/v1/advice": { findings },
  };
  setTransport({
    call: (_: string, args: { method: string; path: string }) => {
      if (args.method === "POST") fixed(args.path);
      return Promise.resolve(replies[args.path]);
    },
  } as unknown as Transport);
}

const opened = vi.fn();
const asked = vi.fn();

const link = (state: "online" | "offline") =>
  act(() =>
    handle({
      type: "link",
      server: "s",
      status:
        state === "online"
          ? { state, via: "tunnel" }
          : { state, retrying: true, failure: { code: "unreachable" } },
    }),
  );

const show = () =>
  render(
    <QueryClientProvider client={client}>
      <UsageView server="s" onOpen={() => undefined} onProject={opened} onAsk={asked} />
    </QueryClientProvider>,
  );

beforeEach(() => link("online"));
afterEach(() => {
  cleanup();
  client.clear();
});

test("une limite absente ou renouvelée ne montre aucun pourcentage", async () => {
  serve({ days: 30, indexing: false, accounts: [claude, codex], sessions: [] });
  show();
  expect(await screen.findByText("Limites indisponibles")).toBeTruthy();
  expect(screen.getByText("Renouvelée")).toBeTruthy();
  expect(screen.queryByText("70 %")).toBeNull();
  // Seule la fenêtre encore ouverte a une barre.
  expect(screen.getAllByRole("meter")).toHaveLength(1);
  expect(screen.getByText("Limite presque atteinte")).toBeTruthy();
});

test("les jours sans donnée restent visibles, et un compte sans relevé n'est pas à zéro", async () => {
  serve({ days: 30, indexing: false, accounts: [claude, codex], sessions: [] });
  show();
  const chart = await screen.findByRole("group", { name: /Tokens par jour/ });
  expect(within(chart).getAllByRole("button")).toHaveLength(7);
  expect(within(chart).getAllByRole("button", { name: /aucune donnée/ })).toHaveLength(6);
  const row = screen.getByRole("rowheader", { name: "Codex" }).closest("tr");
  expect(row?.textContent).toContain("indisponible");
  await userEvent.click(screen.getByRole("radio", { name: "30 jours" }));
  expect(within(chart).getAllByRole("button")).toHaveLength(30);
});

test("hors ligne, les chiffres déjà chargés restent affichés", async () => {
  serve({ days: 30, indexing: true, accounts: [codex], sessions: [] });
  show();
  expect(await screen.findByText("Lecture de l’historique en cours", { selector: "strong" }));
  link("offline");
  expect(screen.getByText(/dernière connexion/)).toBeTruthy();
  expect(screen.getByRole("meter")).toBeTruthy();
});

test("calculs : seuils, période et total", () => {
  expect([79.4, 79.5, 94.5, 100].map(level)).toEqual(["normal", "near", "critical", "reached"]);
  expect(lastDays(3, [], new Date(2026, 2, 1, 8).getTime())).toEqual([
    "2026-02-27",
    "2026-02-28",
    "2026-03-01",
  ]);
  expect(totalOf(codex, new Set([today]))).toBeNull();
  expect(totalOf(claude, new Set([today]))).toEqual(tokens);
});

test("chaque projet a sa part de la période, et s'ouvre s'il est connu", async () => {
  const daily = (count: number, date = today) => [{ date, tokens: { ...tokens, input: count } }];
  serve(
    {
      days: 30,
      indexing: false,
      accounts: [claude],
      sessions: [],
      projects: [
        {
          project_id: "p1",
          name: "atelier",
          tokens,
          daily: daily(21_000),
          tools: [{ tool: "claude", tokens }],
        },
        { project_id: null, name: null, tokens, daily: daily(1000), tools: [] },
        { project_id: "p2", name: "ancien", tokens, daily: daily(1, "2020-01-01"), tools: [] },
      ],
    },
    [{ id: "p1", name: "atelier", path: "/srv/atelier" }],
  );
  show();
  const row = await screen.findByRole("button", { name: /atelier/ });
  expect(row.textContent).toContain("75 %");
  expect(screen.getByText("Hors projet")).toBeTruthy();
  expect(screen.queryByText("ancien")).toBeNull();
  await userEvent.click(row);
  expect(opened).toHaveBeenCalledWith("p1");
});

const habits = {
  replies: 10,
  context_tokens: 2_000_000,
  cold_resumes: 2,
  cold_resume_tokens: 300_000,
  model_switches: 1,
  model_switch_tokens: 4000,
};
const heavy: Schemas["AccountUsage"] = {
  ...claude,
  daily: [
    {
      date: today,
      tokens: { input: 0, output: 0, cache_read: 9_000_000, cache_write: 1_000_000 },
      habits,
    },
  ],
};

test("seules les habitudes vraiment coûteuses sont signalées", () => {
  const usage = { days: 30, indexing: false, accounts: [heavy, codex], sessions: [] };
  const reading = readingOf(usage, new Set([today]));
  expect(reading).toMatchObject({ cached: 90, average: 200_000, costly: ["long", "pauses"] });
  // Une période sans relevé n'est ni bonne ni mauvaise.
  expect(readingOf(usage, new Set())).toMatchObject({ cached: null, average: null, costly: [] });
});

test("un réglage coûteux se retire d'un clic, un autre ouvre une conversation préparée", async () => {
  const user = userEvent.setup();
  const finding = { kind: "cache_off", path: "/home/d/.claude/settings.json" } as const;
  serve(
    { days: 30, indexing: false, accounts: [heavy], sessions: [] },
    [],
    [
      { ...finding, id: "f1", setting: "env.DISABLE_PROMPT_CACHING", fixable: true },
      { ...finding, id: "f2", path: "/home/d/.bashrc", setting: "X", lines: 4, fixable: false },
      {
        id: "f3",
        kind: "long_instructions",
        path: "/home/d/site/CLAUDE.md",
        project_path: "/home/d/site",
        lines: 340,
        fixable: false,
      },
    ],
  );
  show();
  link("online");
  expect(await screen.findByText(/90 %/)).toBeDefined();
  expect(await screen.findByText(/Le réglage DISABLE_PROMPT_CACHING/)).toBeDefined();
  expect(screen.getByText(/à la main.*ligne 4/)).toBeDefined();
  await user.click(screen.getByRole("button", { name: "Rétablir" }));
  expect(fixed).toHaveBeenCalledWith("/v1/advice/f1/fix");
  await user.click(screen.getByRole("button", { name: "Demander à Claude" }));
  expect(asked).toHaveBeenCalledWith(expect.objectContaining({ cwd: "/home/d/site" }));
});
