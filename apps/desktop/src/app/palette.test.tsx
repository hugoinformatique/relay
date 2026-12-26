import { QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Port, Project } from "@/lib/api";
import { client } from "@/lib/server";
import { setTransport, type Transport } from "@/lib/transport";
import { Palette } from "./Palette";

const port: Port = {
  port: 34469,
  host: "127.0.0.1",
  folder: "/srv/atelier-velo",
  branch: "entretien-hiver",
  page: true,
  program: "node",
  project_id: "p1",
};
const project = {
  id: "8313df54f5cf5963",
  name: "facturation",
  path: "/srv/facturation",
} as Project;
const open = vi.fn();
const show = vi.fn();

function palette() {
  const nothing = () => undefined;
  return (
    <QueryClientProvider client={client}>
      <Palette
        others={[]}
        onServer={() => undefined}
        onAddServer={() => undefined}
        onConversation={() => undefined}
        server="s"
        sessions={[]}
        projects={[project]}
        apps={{ list: [port], open, opening: undefined, error: null, reset: nothing }}
        onShow={show}
        onLaunch={nothing}
        onNewSession={nothing}
        onAddProject={nothing}
        onClose={nothing}
      />
    </QueryClientProvider>
  );
}

beforeEach(() => {
  Element.prototype.scrollIntoView = () => undefined;
  setTransport({
    call: () => new Promise(() => undefined),
    onEvent: () => Promise.resolve(() => undefined),
  } as unknown as Transport);
});
afterEach(() => {
  cleanup();
  client.clear();
  vi.clearAllMocks();
});

// Valeurs relevées sur un vrai échec : la recherche approchée trouvait le port dans l'identifiant.
test("un identifiant invisible ne passe pas devant le port cherché", async () => {
  const user = userEvent.setup();
  render(palette());
  await user.type(screen.getByRole("combobox"), "34469");

  const options = screen.getAllByRole("option");
  expect(options.map((option) => option.textContent)).toEqual([expect.stringContaining("34469")]);
  await user.keyboard("{Enter}");
  expect(open).toHaveBeenCalledWith(port);
  expect(show).not.toHaveBeenCalled();
});

test("un projet se trouve par son nom, une action par son texte", async () => {
  const user = userEvent.setup();
  render(palette());
  const search = screen.getByRole("combobox");
  await user.type(search, "facturation{Enter}");
  expect(show).toHaveBeenLastCalledWith({ kind: "project", id: project.id });
  await user.clear(search);
  await user.type(search, "pull requests{Enter}");
  expect(show).toHaveBeenLastCalledWith({ kind: "pulls" });
});
