import { QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Service, ServiceIncident } from "@/lib/api";
import { client, handle } from "@/lib/server";
import { setTransport, type Transport } from "@/lib/transport";
import { failing, stateOf, troubled } from "./services";
import { ServicesView } from "./ServicesView";

const service = (more: Partial<Service> = {}): Service => ({
  id: "claude",
  name: "Claude Code",
  vendor: "Anthropic",
  page: "https://status.claude.com",
  readable: true,
  level: "operational",
  incidents: [],
  read_at_ms: Date.now(),
  ...more,
});
const incident = (more: Partial<ServiceIncident> = {}): ServiceIncident => ({
  name: "Elevated errors",
  phase: "identified",
  direct: true,
  started_at: "2026-12-18T15:27:46Z",
  updated_at: null,
  message: "We are investigating.",
  ...more,
});

const asked = vi.fn();
const opened = vi.fn(() => Promise.resolve());

function serve(services: Service[]) {
  const replies: Record<string, unknown> = {
    "/v1/tools": [
      { id: "claude", installed: true },
      { id: "codex", installed: false },
    ],
    "/v1/assistants": [{ id: "kimi", installed: true }],
  };
  setTransport({
    call: (name: string, args: { path: string }) => {
      if (name !== "services") return Promise.resolve(replies[args.path]);
      asked(args);
      return Promise.resolve(services);
    },
    openUrl: opened,
  } as unknown as Transport);
  render(
    <QueryClientProvider client={client}>
      <ServicesView server="s" />
    </QueryClientProvider>,
  );
}

beforeEach(() =>
  act(() => handle({ type: "link", server: "s", status: { state: "online", via: "tunnel" } })),
);
afterEach(() => {
  cleanup();
  client.clear();
  vi.clearAllMocks();
});

test("suit les outils installés et GitHub, et relit sur demande", async () => {
  serve([service()]);
  expect(await screen.findByText("Vos fournisseurs n’annoncent aucune panne")).toBeTruthy();
  expect(asked).toHaveBeenLastCalledWith({ ids: ["claude", "kimi", "github"] });
  await userEvent.click(screen.getByRole("button", { name: "Relire maintenant" }));
  expect(asked).toHaveBeenLastCalledWith({ ids: ["claude", "kimi", "github"], fresh: true });
  await userEvent.click(
    screen.getByRole("button", { name: "Ouvrir la page de statut de Claude Code" }),
  );
  expect(opened).toHaveBeenCalledWith("https://status.claude.com");
});

test("une panne donne la réponse, puis l'explication du fournisseur", async () => {
  serve([service({ level: "partial_outage", incidents: [incident()] })]);
  expect(await screen.findByText("Anthropic annonce un incident")).toBeTruthy();
  expect(screen.getByText("Panne partielle")).toBeTruthy();
  expect(screen.getByText("We are investigating.")).toBeTruthy();
  expect(screen.getByText("Message d’Anthropic")).toBeTruthy();
});

test("une page muette n'est jamais annoncée en bonne santé", async () => {
  serve([service({ level: null, read_at_ms: null }), service({ id: "github", name: "GitHub" })]);
  expect(await screen.findByText("L’état de Claude Code n’a pas pu être lu")).toBeTruthy();
  expect(screen.getByText("État inconnu")).toBeTruthy();
  expect(screen.queryByText("Vos fournisseurs n’annoncent aucune panne")).toBeNull();
});

test("un fournisseur sans page lisible garde son lien", async () => {
  serve([
    service(),
    service({ id: "gemini", name: "Gemini CLI", readable: false, level: null }),
    service({ id: "goose", name: "Goose", readable: false, level: null, page: null }),
  ]);
  expect(await screen.findByText("À consulter en ligne")).toBeTruthy();
  expect(
    screen.getByRole("button", { name: "Ouvrir la page de statut de Gemini CLI" }),
  ).toBeTruthy();
  expect(screen.getByText("Aucune page publiée")).toBeTruthy();
});

test("seul ce qui touche l'outil compte comme une panne", () => {
  const elsewhere = service({ incidents: [incident({ direct: false })] });
  const unsaid = service({ incidents: [incident({ direct: null })] });
  const planned = service({
    level: "maintenance",
    incidents: [incident({ phase: "maintenance" })],
  });
  const watched = service({ incidents: [incident({ phase: "monitoring" })] });
  expect([elsewhere, unsaid, planned, watched].map(failing)).toEqual([false, false, false, false]);
  expect([elsewhere, unsaid, planned, watched].map(troubled)).toEqual([false, true, true, true]);
  expect(failing(service({ incidents: [incident()] }))).toBe(true);
  expect(stateOf(watched)).toBe("Rétabli, sous surveillance");
});
