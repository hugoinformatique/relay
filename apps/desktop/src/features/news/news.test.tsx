import { QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AppState, Server } from "@/lib/api";
import { client } from "@/lib/server";
import { setTransport, type Transport } from "@/lib/transport";
import { NewsDialog } from "./NewsDialog";
import { destination } from "./open";
import { announced, RELEASES, unseen, type Release } from "./notes";
import { useNews } from "./useNews";

const release = (version: string, items: Release["items"] = []): Release => ({
  version,
  date: "2026-01-01",
  title: `Version ${version}`,
  items,
});
const releases = ["0.6.0", "0.5.0", "0.4.0", "0.3.0"].map((version) => release(version));

const done = { id: "a", step: "done" } as Server;
const state = (seen: string | null, servers: Server[] = []) =>
  ({ version: "0.4.0", seen_version: seen, servers }) as unknown as AppState;

const call = vi.fn(() => Promise.resolve(null));
beforeEach(() => setTransport({ call } as unknown as Transport));
afterEach(() => {
  cleanup();
  client.clear();
  call.mockClear();
});

function Probe({ read }: { read: AppState }) {
  const news = useNews(read);
  return (
    <button onClick={news.close}>{news.pending ? news.pending.latest.version : "rien"}</button>
  );
}
const probe = (read: AppState) => (
  <QueryClientProvider client={client}>
    <Probe read={read} />
  </QueryClientProvider>
);

test("première installation : rien ne s'ouvre, la version est mémorisée, même le serveur posé", async () => {
  const view = render(probe(state(null)));
  await act(() => Promise.resolve());
  expect(call).toHaveBeenCalledWith("news_seen", { version: "0.4.0" });
  view.rerender(probe(state(null, [done])));
  expect(screen.getByRole("button").textContent).toBe("rien");
});

test("venu d'une version sans mémoire avec un serveur : la version courante s'annonce", () => {
  render(probe(state(null, [done])));
  expect(screen.getByRole("button").textContent).toBe("0.4.0");
  expect(call).not.toHaveBeenCalled();
});

test("une version déjà vue ne revient pas", () => {
  render(probe(state("0.4.0", [done])));
  expect(screen.getByRole("button").textContent).toBe("rien");
  expect(call).not.toHaveBeenCalled();
});

test("versions sautées : la dernière, puis les autres jusqu'à la dernière vue", () => {
  const news = unseen("0.6.0", "0.3.0", true, releases);
  expect(news?.latest.version).toBe("0.6.0");
  expect(news?.skipped.map(({ version }) => version)).toEqual(["0.5.0", "0.4.0"]);
  // Une version écrite d'avance dans le fichier n'est pas encore là.
  expect(unseen("0.4.0", "0.3.0", true, releases)?.skipped).toEqual([]);
  // Retour en arrière, ou version sans notes : rien.
  expect(unseen("0.4.0", "0.5.0", true, releases)).toBeUndefined();
  expect(unseen("0.7.0", "0.3.0", true, releases)).toBeUndefined();
});

const item = { kind: "fixed", on: ["mac"], title: "Titre", body: "Texte.", open: "usage" };
const manifest = (change: object = {}) =>
  JSON.stringify({ ...release("0.5.0"), items: [item], ...change });

test("les notes du manifeste ne passent qu'exactement formées", () => {
  const read = announced(manifest(), "0.5.0");
  expect(read?.items).toEqual([{ kind: "fixed", on: ["mac"], title: "Titre", body: "Texte." }]);
  const refused = [
    undefined,
    "Corrections diverses",
    "null",
    "[]",
    manifest({ version: "0.4.9" }),
    manifest({ date: "hier" }),
    manifest({ items: [] }),
    manifest({ items: Array.from({ length: 31 }, () => item) }),
    manifest({ items: [{ ...item, kind: "promo" }] }),
    manifest({ items: [{ ...item, on: ["web"] }] }),
    manifest({ items: [{ ...item, body: "a".repeat(161) }] }),
    manifest({ items: [{ ...item, title: { html: "<b>" } }] }),
    manifest({ items: [item, null] }),
    manifest({ title: "Sens\u202Einversé" }),
    manifest({ extra: "a".repeat(20_000) }),
  ];
  expect(refused.map((notes) => announced(notes, "0.5.0"))).toEqual(refused.map(() => null));
});

test("« Essayer » ouvre l'écran nommé, et un nom inconnu n'a pas de bouton", async () => {
  const show = vi.fn();
  const close = vi.fn();
  const news = {
    latest: release("0.4.0", [
      { kind: "new", on: ["mac"], title: "Connu", body: "a", open: "usage" },
      { kind: "new", on: ["mac"], title: "Inconnu", body: "b", open: "toString" },
      { kind: "new", on: ["iphone"], title: "Ailleurs", body: "c" },
    ]),
    skipped: [],
  };
  render(<NewsDialog news={news} places={{ show, newSession: vi.fn() }} onClose={close} />);
  expect(screen.getAllByRole("button", { name: /^Essayer/ })).toHaveLength(1);
  expect(screen.getByRole("heading", { name: "Sur l’iPhone" })).toBeTruthy();
  await userEvent.click(screen.getByRole("button", { name: "Essayer : Connu" }));
  expect(close).toHaveBeenCalledOnce();
  expect(show).toHaveBeenCalledWith({ kind: "usage" });
});

test("chaque écran nommé dans les notes publiées s'ouvre vraiment", () => {
  const named = RELEASES.flatMap(({ items }) => items.flatMap(({ open }) => open ?? []));
  expect(named.length).toBeGreaterThan(0);
  expect(named.filter((name) => !destination(name))).toEqual([]);
});
