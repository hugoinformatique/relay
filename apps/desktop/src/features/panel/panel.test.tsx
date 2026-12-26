import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, test } from "vitest";
import type { Chat, Server, Session } from "@/lib/api";
import { t } from "@/lib/text";
import { client, doze, handle } from "@/lib/server";
import { Failure, setTransport, type CoreEvent } from "@/lib/transport";
import { arrange } from "./data";
import { Panel } from "./Panel";
import { setShown } from "./shown";

const server = (id: string, name: string): Server => ({ id, name, step: "done" }) as Server;

const session = (id: string, more: Partial<Session> = {}): Session => ({
  id,
  name: id,
  kind: "claude",
  state: "running",
  cwd: "/home/camille/atelier",
  working: false,
  waiting: false,
  last_activity_ms: 1,
  cols: 80,
  rows: 24,
  viewers: 0,
  created_at_ms: 0,
  ...more,
});

const chat = (requests: Chat["requests"] = []): Chat => ({
  state: "ready",
  epoch: "e",
  revision: 1,
  full: true,
  has_earlier: false,
  items: [],
  removed: [],
  busy: false,
  requests,
  agents: [],
});

const approval = {
  id: "r1",
  content: {
    type: "approval",
    tool: { name: "Bash", action: "command", subject: "rm -rf build", files: [] },
    choices: [
      { id: "oui", effect: "allow" },
      { id: "non", effect: "deny" },
    ],
  },
} as unknown as Chat["requests"][number];

interface World {
  servers: Server[];
  sessions: Record<string, Session[]>;
  chats?: Record<string, Chat>;
  pulse?: { server: string; session: string; mood: string }[];
  /** Routes qui échouent, avec leur méthode. */
  broken?: string[];
}

/** Le cœur, vu par la page : ce qu'elle lit et ce qu'elle lui demande d'écrire. */
function world({ servers, sessions, chats = {}, pulse = [], broken = [] }: World) {
  const written: { method: string; path: string; body: unknown }[] = [];
  const shell: { command: string; args: unknown }[] = [];
  const called: string[] = [];
  let reads = 0;
  setTransport({
    call: (<T,>(name: string, args: Record<string, unknown> = {}) => {
      called.push(name);
      if (name === "state") return Promise.resolve({ servers } as T);
      if (name === "pulse") return Promise.resolve({ lines: pulse } as T);
      if (name !== "api") return Promise.resolve(null as T);
      const { server, method, path, body } = args as Record<string, string>;
      const route = `${method} ${path?.split("?")[0]}`;
      if (broken.includes(route)) return Promise.reject(new Failure("offline"));
      if (method !== "GET") {
        written.push({ method: method!, path: path!, body });
        if (route === "POST /v1/sessions") {
          const made = session("neuve");
          sessions[server!] = [...(sessions[server!] ?? []), made];
          return Promise.resolve(made as T);
        }
        return Promise.resolve({ items: [] } as T);
      }
      if (path === "/v1/sessions") {
        reads += 1;
        return Promise.resolve((sessions[server!] ?? []) as T);
      }
      const talk = /^\/v1\/sessions\/([^/]+)\/chat(\?|$)/.exec(path!);
      if (talk) return Promise.resolve((chats[talk[1]!] ?? chat()) as T);
      if (path === "/v1/projects") {
        return Promise.resolve([{ id: "p", name: "atelier", path: "/home/camille/atelier" }] as T);
      }
      if (path === "/v1/tools") return Promise.resolve([{ id: "claude", installed: true }] as T);
      return Promise.reject(new Failure("not_found"));
    }) as never,
    onEvent: () => () => undefined,
    shell: (command: string, args?: object) => {
      shell.push({ command, args });
      return Promise.resolve();
    },
  } as never);
  return { written, shell, called, reads: () => reads };
}

function open(servers: Server[]) {
  render(<Panel />);
  act(() => {
    setShown(true);
    for (const { id } of servers) {
      handle({ type: "link", server: id, status: { state: "online", via: "tunnel" } });
    }
  });
}

const guard = () => new Promise((resolve) => setTimeout(resolve, 500));

afterEach(() => {
  cleanup();
  act(() => setShown(false));
  doze(false);
  client.clear();
  localStorage.clear();
});

test("ce qui attend une réponse passe avant le travail, le terminé puis le reste", () => {
  const one = server("a", "Atelier");
  const entry = (s: Session) => ({ server: one, session: s });
  const groups = arrange(
    [
      entry(session("vieille", { last_activity_ms: 1 })),
      entry(session("recente", { last_activity_ms: 9 })),
      entry(session("finie")),
      entry(session("affairee", { working: true })),
      entry(session("question", { waiting: true, working: true })),
      entry(session("coupee", { waiting: true, state: "interrupted" })),
    ],
    { lines: [{ server: "a", session: "finie", mood: "done" }] },
  );
  const names = Object.fromEntries(
    Object.entries(groups).map(([group, list]) => [group, list.map((e) => e.session.id)]),
  );
  expect(names).toEqual({
    asking: ["question"],
    working: ["affairee"],
    done: ["finie"],
    recent: ["recente", "vieille", "coupee"],
  });
});

describe("accueil", () => {
  const asking = () => ({
    servers: [server("a", "Atelier")],
    sessions: { a: [session("q1", { waiting: true })] },
    chats: { q1: chat([approval]) },
  });

  test("on y répond sans entrer, avec la commande entière", async () => {
    const seen = world(asking());
    open(asking().servers);
    expect((await screen.findByRole("group", { name: /commande/i })).textContent).toContain(
      "rm -rf build",
    );
    await guard();
    await userEvent.keyboard("1");
    await waitFor(() => expect(seen.written).toHaveLength(1));
    expect(seen.written[0]).toMatchObject({
      path: "/v1/sessions/q1/chat/requests/r1",
      body: { type: "choice", id: "oui" },
    });
    expect(screen.queryByRole("button", { name: "Retour" })).toBeNull();
  });

  test("une frappe déjà partie ne répond pas, même après une réouverture", async () => {
    const seen = world(asking());
    open(asking().servers);
    await screen.findByRole("group", { name: /commande/i });
    await userEvent.keyboard("1");
    await guard();
    act(() => setShown(false));
    act(() => setShown(true));
    await userEvent.keyboard("1");
    expect(seen.written).toEqual([]);
  });

  test("Échap ferme le panneau sans rien répondre", async () => {
    const seen = world(asking());
    open(asking().servers);
    await screen.findByRole("group", { name: /commande/i });
    await guard();
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(seen.shell).toEqual([{ command: "panel_hide" }]));
    expect(seen.written).toEqual([]);
  });

  test("Échap dans une réponse libre ne l'écarte pas", async () => {
    const question = {
      id: "r2",
      content: {
        type: "questions",
        questions: [
          { id: "q", question: "Quel jour ?", options: [], multiple: false, free_text: true },
        ],
      },
    } as unknown as Chat["requests"][number];
    const seen = world({ ...asking(), chats: { q1: chat([question]) } });
    open(asking().servers);
    await userEvent.type(await screen.findByRole("textbox", { name: "Quel jour ?" }), "samedi");
    await guard();
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(seen.shell).toEqual([{ command: "panel_hide" }]));
    expect(seen.written).toEqual([]);
  });

  test("Échap dans un refus écrit annule le refus sans fermer le panneau", async () => {
    const seen = world(asking());
    open(asking().servers);
    await screen.findByRole("group", { name: /commande/i });
    await guard();
    await userEvent.keyboard("2");
    await userEvent.type(await screen.findByRole("textbox"), "autrement");
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(seen.shell).toEqual([]);
    expect(seen.written).toEqual([]);
  });

  test("les groupes se lisent dans l'ordre de ce qui presse", async () => {
    world({
      servers: [server("a", "Atelier")],
      sessions: {
        a: [
          session("calme", { last_activity_ms: 9 }),
          session("finie"),
          session("affairee", { working: true }),
          session("question", { waiting: true }),
        ],
      },
      pulse: [{ server: "a", session: "finie", mood: "done" }],
    });
    open([server("a", "Atelier")]);
    await waitFor(() =>
      expect(screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent)).toEqual([
        t.panel.groups.asking,
        t.panel.groups.working,
        t.panel.groups.done,
        t.panel.groups.recent,
      ]),
    );
  });

  test("le serveur n'est nommé que s'il y en a plusieurs", async () => {
    const two = [server("a", "Atelier"), server("b", "Fournil")];
    world({ servers: two, sessions: { a: [session("un")], b: [session("deux")] } });
    open(two);
    await screen.findByRole("button", { name: /^un.*Atelier/ });
    screen.getByRole("button", { name: /^deux.*Fournil/ });
    cleanup();
    client.clear();
    act(() => setShown(false));
    world({ servers: [two[0]!], sessions: { a: [session("un")] } });
    open([two[0]!]);
    expect((await screen.findByRole("button", { name: /^un/ })).textContent).not.toContain(
      "Atelier",
    );
  });

  test("une session de terminal ouvre la grande fenêtre, et le dit", async () => {
    const seen = world({
      servers: [server("a", "Atelier")],
      sessions: { a: [session("t1", { kind: "shell" })] },
    });
    open([server("a", "Atelier")]);
    await userEvent.click(await screen.findByRole("button", { name: /s’ouvre dans Relay/ }));
    await waitFor(() =>
      expect(seen.shell).toEqual([
        { command: "panel_open", args: { server: "a", session: "t1", draft: null } },
      ]),
    );
  });
});

test("le brouillon reste d'une ouverture à l'autre, puis déménage dans la grande fenêtre", async () => {
  const seen = world({
    servers: [server("a", "Atelier")],
    sessions: { a: [session("brouillon")] },
  });
  open([server("a", "Atelier")]);
  await userEvent.click(await screen.findByRole("button", { name: /^brouillon/ }));
  await userEvent.type(await screen.findByRole("textbox"), "à moitié écrit");
  act(() => setShown(false));
  act(() => setShown(true));
  expect(screen.getByRole<HTMLTextAreaElement>("textbox").value).toBe("à moitié écrit");
  await userEvent.keyboard("{Escape}");
  await userEvent.click(await screen.findByRole("button", { name: /^brouillon/ }));
  expect((await screen.findByRole<HTMLTextAreaElement>("textbox")).value).toBe("à moitié écrit");

  await userEvent.click(screen.getByRole("button", { name: "Ouvrir dans Relay" }));
  await waitFor(() =>
    expect(seen.shell.at(-1)).toEqual({
      command: "panel_open",
      args: { server: "a", session: "brouillon", mode: "chat", draft: "à moitié écrit" },
    }),
  );
  await waitFor(() => expect(screen.getByRole<HTMLTextAreaElement>("textbox").value).toBe(""));
});

test("une demande qui ne part pas attend dans la saisie de sa session", async () => {
  const seen = world({
    servers: [server("a", "Atelier")],
    sessions: { a: [] },
    broken: ["POST /v1/sessions/neuve/queue"],
  });
  open([server("a", "Atelier")]);
  await userEvent.click((await screen.findAllByRole("button", { name: "Nouvelle demande" }))[0]!);
  await userEvent.type(screen.getByRole("textbox", { name: "Votre demande" }), "Range l'atelier");
  await waitFor(() =>
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Envoyer" }).disabled).toBe(false),
  );
  await userEvent.keyboard("{Enter}");
  await screen.findByText(/Elle vous attend dans la saisie/);
  await waitFor(() =>
    expect(screen.getByRole<HTMLTextAreaElement>("textbox").value).toBe("Range l'atelier"),
  );
  expect(seen.written.filter(({ path }) => path === "/v1/sessions")).toHaveLength(1);
});

test("une nouvelle demande ouvre la session puis y dépose le texte", async () => {
  const seen = world({ servers: [server("a", "Atelier")], sessions: { a: [] } });
  open([server("a", "Atelier")]);
  await userEvent.click((await screen.findAllByRole("button", { name: "Nouvelle demande" }))[0]!);
  const form = screen.getByRole("textbox").closest("form")!;
  await userEvent.selectOptions(
    await within(form).findByRole("combobox", { name: "Projet" }),
    await within(form).findByRole("option", { name: "atelier" }),
  );
  await userEvent.type(screen.getByRole("textbox"), "Range");
  await userEvent.keyboard("{Enter}");
  await waitFor(() => expect(seen.written).toHaveLength(2));
  expect(seen.written[0]?.body).toMatchObject({ kind: "claude", cwd: "/home/camille/atelier" });
  expect(seen.written[1]).toMatchObject({
    path: "/v1/sessions/neuve/queue",
    body: { text: "Range" },
  });
});

test("cachée, la page ne relit rien ; au retour, elle rattrape", async () => {
  const seen = world({ servers: [server("a", "Atelier")], sessions: { a: [session("u")] } });
  open([server("a", "Atelier")]);
  await screen.findByRole("button", { name: /^u/ });
  act(() => setShown(false));
  await waitFor(() => expect(seen.called).toContain("seen"));
  const before = seen.reads();
  const changed: CoreEvent = {
    type: "agent",
    server: "a",
    event: { type: "changed", topic: "sessions" },
  };
  act(() => handle(changed));
  // Une relecture ne part pas sur l'instant : lui laisser le temps de se montrer.
  await act(guard);
  expect(seen.reads()).toBe(before);
  act(() => setShown(true));
  await waitFor(() => expect(seen.reads()).toBeGreaterThan(before));
});

test("les flèches parcourent les conversations et Entrée ouvre", async () => {
  world({
    servers: [server("a", "Atelier")],
    sessions: { a: [session("haut", { last_activity_ms: 2 }), session("bas")] },
  });
  open([server("a", "Atelier")]);
  await screen.findByRole("button", { name: /^haut/ });
  await userEvent.keyboard("{ArrowDown}{ArrowDown}{Enter}");
  await screen.findByRole("heading", { name: "bas" });
});

test("sans serveur, un bouton ouvre Relay", async () => {
  const seen = world({ servers: [], sessions: {} });
  open([]);
  await userEvent.click(await screen.findByRole("button", { name: "Ouvrir Relay" }));
  await waitFor(() => expect(seen.shell[0]?.command).toBe("panel_open"));
});
