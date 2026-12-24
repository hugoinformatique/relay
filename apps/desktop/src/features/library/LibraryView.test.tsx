import { QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Schemas } from "@/lib/api";
import { client, handle } from "@/lib/server";
import { setTransport, type Transport } from "@/lib/transport";
import { LibraryView } from "./LibraryView";

const pick = { source: "acme/skills", path: "devis", name: "devis", summary: "Prépare un devis." };
const owned: Schemas["InstalledSkill"] = {
  id: "i1",
  name: "devis",
  source: "acme/skills",
  path: "devis",
  commit: "a".repeat(40),
  tree: "t1",
  tools: ["claude"],
  folders: ["/home/d/.claude/skills/devis"],
  installed_at_ms: 0,
  modified: false,
};
const skill = (name: string): Schemas["Skill"] => ({
  name,
  description: `Description de ${name}`,
  tool: "claude",
  scope: "user",
  path: `/home/d/.claude/skills/${name}/SKILL.md`,
});

const sent = vi.fn();

function serve(
  installed: Schemas["InstalledSkill"][],
  skills: Schemas["Skill"][] = [],
  tree = "t1",
) {
  const replies: Record<string, unknown> = {
    "/v1/library": {
      banks: [{ source: "acme/skills", title: "Acme", summary: "Pour les artisans." }],
      picks: [{ ...pick, theme: "services" }],
      installed,
    },
    "/v1/library/bank?source=acme%2Fskills": {
      source: "acme/skills",
      commit: "b".repeat(40),
      skills: [{ path: "devis", name: "devis", tree }],
      truncated: false,
    },
    "/v1/tools": [
      { id: "claude", installed: true },
      { id: "codex", installed: true },
    ],
    "/v1/accounts": { accounts: [], detected: [] },
    "/v1/config/skills": { skills, problems: [] },
  };
  setTransport({
    call: (_: string, args: { method: string; path: string; body?: unknown }) => {
      if (args.method !== "GET") sent(args.method, args.path, args.body);
      if (args.path.startsWith("/v1/library/skill?")) {
        return Promise.resolve({
          ...pick,
          commit: "b".repeat(40),
          tree,
          content: "# Devis",
          truncated: false,
          files: [{ path: "SKILL.md", size_bytes: 7, program: false }],
          warnings: ["hooks"],
        });
      }
      return Promise.resolve(replies[args.path] ?? null);
    },
  } as unknown as Transport);
}

const show = () =>
  render(
    <QueryClientProvider client={client}>
      <LibraryView server="s" />
    </QueryClientProvider>,
  );

beforeEach(() =>
  act(() => handle({ type: "link", server: "s", status: { state: "online", via: "tunnel" } })),
);
afterEach(() => {
  cleanup();
  client.clear();
  sent.mockClear();
});

test("une skill s'installe pour les outils choisis, après ses avertissements", async () => {
  const user = userEvent.setup();
  serve([]);
  show();
  await user.click(await screen.findByRole("button", { name: /^devis/ }));
  const sheet = within(await screen.findByRole("dialog"));
  expect(await sheet.findByText(/se lancent toutes seules/)).toBeTruthy();
  expect(sheet.getByText("Licence non précisée")).toBeTruthy();
  await user.click(sheet.getByRole("checkbox", { name: "Codex" }));
  await user.click(sheet.getByRole("button", { name: "Installer" }));
  expect(sent).toHaveBeenCalledWith(
    "POST",
    "/v1/library/install",
    expect.objectContaining({ tools: ["claude"], replace: false, commit: "b".repeat(40) }),
  );
  expect(await screen.findByText(/devis est installée/)).toBeTruthy();
});

test("une skill à jour ne propose rien, une plus récente se met à jour", async () => {
  const user = userEvent.setup();
  serve([owned]);
  show();
  await user.click(await screen.findByRole("button", { name: /^devis.*Installée$/ }));
  expect(await screen.findByText("Installée et à jour")).toBeTruthy();
  cleanup();
  client.clear();

  serve([owned], [], "t2");
  show();
  await user.click(await screen.findByRole("button", { name: /^devis/ }));
  expect(await screen.findByRole("button", { name: "Mettre à jour" })).toBeTruthy();
});

test("retirer une skill modifiée à la main demande confirmation", async () => {
  const user = userEvent.setup();
  serve([{ ...owned, modified: true }], [skill("devis"), skill("autre")]);
  show();
  await user.click(await screen.findByRole("radio", { name: "Installées" }));
  // Ce que Relay a installé n'est pas répété parmi les autres.
  expect(await screen.findByText("autre")).toBeTruthy();
  expect(screen.getAllByText("devis")).toHaveLength(1);
  await user.click(screen.getByRole("button", { name: "Retirer" }));
  expect(sent).not.toHaveBeenCalled();
  const dialog = within(await screen.findByRole("dialog"));
  await user.click(dialog.getByRole("button", { name: "Retirer" }));
  expect(sent).toHaveBeenCalledWith("DELETE", "/v1/library/installed/i1?force=true", undefined);
});

test("la recherche n'apparaît qu'au-delà de douze skills et ignore les accents", async () => {
  serve(
    [],
    Array.from({ length: 12 }, (_, index) => skill(`s${index}`)),
  );
  show();
  await userEvent.click(await screen.findByRole("radio", { name: "Installées" }));
  expect(await screen.findByText("s1")).toBeTruthy();
  expect(screen.queryByLabelText("Rechercher une skill")).toBeNull();
  cleanup();
  client.clear();

  serve(
    [],
    [...Array.from({ length: 12 }, (_, index) => skill(`s${index}`)), skill("réservation")],
  );
  show();
  await userEvent.click(await screen.findByRole("radio", { name: "Installées" }));
  const search = await screen.findByLabelText("Rechercher une skill");
  await userEvent.type(search, "RESERV");
  expect(screen.getByText("réservation")).toBeTruthy();
  expect(screen.queryByText("s1")).toBeNull();
  await userEvent.type(search, "zz");
  expect(screen.getByText("Aucun résultat")).toBeTruthy();
});
