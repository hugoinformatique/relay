import { QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Service, Session } from "@/lib/api";
import { client, handle } from "@/lib/server";
import { setTransport, type Transport } from "@/lib/transport";
import { Banner } from "./Banner";
import type { useAgentUpdate } from "./updates";

const agent = {
  version: { data: undefined },
  update: { isPending: false },
} as unknown as ReturnType<typeof useAgentUpdate>;

const session = (kind: Session["kind"], assistant?: string): Session => ({
  id: "one",
  name: "session",
  kind,
  assistant,
  cwd: "/home/demo",
  cols: 80,
  rows: 24,
  created_at_ms: 0,
  state: "running",
  viewers: 0,
});

const down = (name: string): Service => ({
  id: "kimi",
  name: "Kimi Code",
  vendor: "Moonshot AI",
  page: null,
  readable: true,
  level: "partial_outage",
  incidents: [
    { name, phase: "identified", direct: true, started_at: null, updated_at: null, message: null },
  ],
  read_at_ms: Date.now(),
});

let services: Service[] = [];
const see = vi.fn();
const banner = (shown?: Session) => (
  <QueryClientProvider client={client}>
    <Banner server="s" agent={agent} session={shown} onSwitch={vi.fn()} onServices={see} />
  </QueryClientProvider>
);
const TITLE = "Moonshot AI annonce un incident sur Kimi Code : panne partielle";

beforeEach(() => {
  act(() => handle({ type: "link", server: "s", status: { state: "online", via: "tunnel" } }));
  const replies: Record<string, unknown> = {
    "/v1/tools": [],
    "/v1/assistants": [{ id: "kimi", installed: true }],
    "/v1/accounts": { accounts: [], detected: [] },
    "/v1/sessions": [],
  };
  setTransport({
    call: (name: string, args: { path: string }) =>
      Promise.resolve(name === "services" ? services : (replies[args.path] ?? null)),
  } as unknown as Transport);
});
afterEach(() => {
  cleanup();
  client.clear();
});

test("la panne du fournisseur s'annonce sur la session qui en dépend, pas sur les autres", async () => {
  services = [down("Premier")];
  const { rerender } = render(banner(session("assistant", "kimi")));
  expect(await screen.findByText(TITLE)).toBeTruthy();
  await userEvent.click(screen.getByRole("button", { name: "Voir l’incident" }));
  expect(see).toHaveBeenCalled();
  for (const other of [session("shell"), session("claude"), undefined]) {
    rerender(banner(other));
    expect(screen.queryByText(TITLE)).toBeNull();
  }
});

test("écarté, un incident ne revient pas ; un nouveau se montre", async () => {
  services = [down("Premier")];
  render(banner(session("assistant", "kimi")));
  await userEvent.click(await screen.findByRole("button", { name: "Plus tard" }));
  expect(screen.queryByText(TITLE)).toBeNull();
  services = [down("Second")];
  await act(() => client.invalidateQueries({ queryKey: ["services"] }));
  expect(await screen.findByText(TITLE)).toBeTruthy();
});
