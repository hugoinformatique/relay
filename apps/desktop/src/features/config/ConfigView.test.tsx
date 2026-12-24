import { QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test } from "vitest";
import { client, handle } from "@/lib/server";
import { setTransport, type Transport } from "@/lib/transport";
import { ConfigView } from "./ConfigView";

function serve(more: Record<string, unknown> = {}) {
  const replies: Record<string, unknown> = {
    "/v1/projects": [{ id: "p1", name: "facturation", path: "/home/demo/facturation" }],
    "/v1/accounts": { accounts: [], detected: [] },
    "/v1/config/mcp": { servers: [], problems: [] },
    "/v1/config/mcp?project=p1": {
      servers: [],
      problems: [{ path: "/home/demo/facturation/.mcp.json", message: "JSON invalide" }],
    },
    "/v1/config/instructions": { files: [] },
    "/v1/config/mcp/health": { checking: false, servers: [] },
    ...more,
  };
  setTransport({
    call: (_: string, args: { path: string }) => Promise.resolve(replies[args.path]),
  } as unknown as Transport);
}

const show = () =>
  render(
    <QueryClientProvider client={client}>
      <ConfigView server="s" />
    </QueryClientProvider>,
  );

beforeEach(() =>
  act(() => handle({ type: "link", server: "s", status: { state: "online", via: "tunnel" } })),
);
afterEach(() => {
  cleanup();
  client.clear();
});

test("états vides distincts et filtre par projet", async () => {
  serve();
  show();
  expect(await screen.findByText("Aucun serveur MCP")).toBeTruthy();
  await userEvent.click(screen.getByRole("radio", { name: /^Consignes/ }));
  expect(screen.getByText("Aucune consigne")).toBeTruthy();
  await userEvent.click(screen.getByRole("radio", { name: /^MCP/ }));
  await userEvent.selectOptions(screen.getByRole("combobox"), "p1");
  expect(await screen.findByText("Un fichier n’a pas pu être lu")).toBeTruthy();
});

const declared = (scope: string) => ({
  name: "documentation",
  tool: "claude",
  account_id: "claude",
  scope,
  transport: "http",
  env_names: [],
  header_names: [],
  hidden_args: 0,
  source_path: `/home/demo/${scope}.json`,
});
const checked = (name: string, state: string) => ({
  name,
  state,
  tool: "claude",
  account_id: "claude",
});

test("l'état va aux serveurs des réglages, les connecteurs à relier restent repliés", async () => {
  serve({
    "/v1/config/mcp": { servers: [declared("user"), declared("project")], problems: [] },
    "/v1/config/mcp/health": {
      checking: false,
      servers: [
        checked("documentation", "needs_login"),
        checked("claude.ai Agenda", "connected"),
        checked("claude.ai Messagerie", "needs_login"),
      ],
    },
  });
  show();
  // La vérification porte sur les réglages du compte : le serveur de même nom d'un projet n'en hérite pas.
  expect(await screen.findAllByText("À reconnecter")).toHaveLength(1);
  expect(screen.getAllByRole("button", { name: "Se reconnecter à documentation" })).toHaveLength(1);
  const connector = screen.getByText("Agenda").closest("li")!;
  expect(within(connector).getByText("Connecté")).toBeTruthy();
  expect(connector.closest("details")).toBeNull();
  const idle = screen.getByText("Messagerie").closest("details")!;
  expect(idle.open).toBe(false);
  expect(within(idle).getByText("Un autre serveur disponible")).toBeTruthy();
});
