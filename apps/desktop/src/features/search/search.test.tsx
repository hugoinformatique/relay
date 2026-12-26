import { QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { Palette } from "@/app/Palette";
import { client, handle } from "@/lib/server";
import { setTransport, type Transport } from "@/lib/transport";

/** Réponses retenues, pour les faire arriver dans l'ordre voulu. */
const asked = new Map<string, (value: unknown) => void>();
let capabilities = ["search"];

const found = (words: string) => ({
  partial: true,
  conversations: [
    {
      // Un identifiant qui ne ressemble pas aux mots : refiltrée, la ligne disparaîtrait.
      conversation_id: `id-${words.length}`,
      kind: "claude",
      account_id: null,
      session_id: null,
      name: `Conversation ${words}`,
      folder: null,
      project_path: null,
      last_at_ms: null,
      hits_total: 1,
      hits: [{ speaker: "user", at_ms: null, before: "", matched: words, after: "" }],
    },
  ],
});

function palette(chosen: () => void) {
  const nothing = () => undefined;
  return (
    <QueryClientProvider client={client}>
      <Palette
        server="s"
        others={[]}
        sessions={[]}
        projects={[]}
        apps={{ list: [], open: nothing, opening: undefined, error: null, reset: nothing }}
        onShow={nothing}
        onLaunch={nothing}
        onNewSession={nothing}
        onAddProject={nothing}
        onServer={nothing}
        onAddServer={nothing}
        onConversation={chosen}
        onClose={nothing}
      />
    </QueryClientProvider>
  );
}

beforeEach(() => {
  asked.clear();
  capabilities = ["search"];
  Element.prototype.scrollIntoView = () => undefined;
  setTransport({
    call: (_: string, args: { path: string }) => {
      if (args.path === "/v1/health") return Promise.resolve({ capabilities });
      if (!args.path.startsWith("/v1/search")) return new Promise(() => undefined);
      const words = new URLSearchParams(args.path.split("?")[1]).get("q") ?? "";
      return new Promise((done) => asked.set(words, done));
    },
    onEvent: () => Promise.resolve(() => undefined),
  } as unknown as Transport);
  handle({ type: "link", server: "s", status: { state: "online" } } as never);
});
afterEach(() => {
  cleanup();
  client.clear();
});

const sent = (words: string) => vi.waitFor(() => expect(asked.has(words)).toBe(true));
const answer = (words: string) =>
  act(() => {
    asked.get(words)?.(found(words));
    return Promise.resolve();
  });

test("une réponse arrivée après une nouvelle frappe n'est pas montrée", async () => {
  const user = userEvent.setup();
  const chosen = vi.fn();
  render(palette(chosen));
  const field = screen.getByRole("combobox");
  await screen.findByPlaceholderText(/mots d’une conversation/);
  await user.type(field, "ab");
  await new Promise((done) => setTimeout(done, 400));
  expect(asked.size).toBe(0);
  await user.type(field, "c");
  await sent("abc");
  await user.type(field, "d");
  await sent("abcd");
  await answer("abc");
  expect(screen.queryByText("Conversation abc")).toBeNull();
  await answer("abcd");
  expect(await screen.findByText("Conversation abcd")).toBeTruthy();
  expect(screen.getByText("Les plus anciennes n’ont pas été lues")).toBeTruthy();
  await user.keyboard("{Enter}");
  expect(chosen).toHaveBeenCalledWith(expect.objectContaining({ conversation_id: "id-4" }));
  // Dès la frappe suivante, ce qui répondait aux mots d'avant n'est plus montré.
  await user.type(field, "e");
  expect(screen.queryByText("Conversation abcd")).toBeNull();
});

test("un agent qui ne sait pas chercher n'est pas interrogé", async () => {
  capabilities = [];
  const user = userEvent.setup();
  render(palette(() => undefined));
  await user.type(screen.getByRole("combobox"), "remorque");
  await new Promise((done) => setTimeout(done, 400));
  expect(asked.size).toBe(0);
  expect(screen.getByText("Aucun résultat")).toBeTruthy();
});

test("une commande qui correspond reste devant les conversations trouvées", async () => {
  const user = userEvent.setup();
  render(palette(() => undefined));
  await screen.findByPlaceholderText(/mots d’une conversation/);
  await user.type(screen.getByRole("combobox"), "réglages");
  await sent("réglages");
  await answer("réglages");
  await screen.findByText("Conversation réglages");
  const options = screen.getAllByRole("option");
  expect(options.at(-1)?.textContent).toContain("Conversation réglages");
  expect(screen.getByRole("option", { selected: true }).textContent).toBe("Réglages");
});
