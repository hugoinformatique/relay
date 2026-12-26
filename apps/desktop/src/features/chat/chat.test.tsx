import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, test, vi } from "vitest";
import type { Chat, ChatItem, ChatRequest, ChatTool } from "@/lib/api";
import { client } from "@/lib/server";
import { QueryClientProvider } from "@tanstack/react-query";
import { matching } from "./Composer";
import { merge } from "./data";
import { lines } from "./Diff";
import { inline, parse, tokens } from "./markdown";
import { Request } from "./Request";
import { group, touched } from "./turns";

afterEach(cleanup);

const item = (order: number, content: ChatItem["content"]): ChatItem => ({
  id: `i${order}`,
  order,
  at_ms: null,
  content,
});
const tool = (more: Partial<ChatTool>): ChatItem["content"] => ({
  type: "tool",
  name: "Edit",
  action: "edit",
  state: "done",
  output_truncated: false,
  files: [],
  tasks: [],
  answers: [],
  ...more,
});
const says = (text: string): ChatItem["content"] => ({ type: "assistant", text, streaming: false });
const chat = (more: Partial<Chat>): Chat => ({
  state: "ready",
  epoch: "e",
  revision: 1,
  full: false,
  has_earlier: false,
  items: [],
  removed: [],
  busy: false,
  requests: [],
  agents: [],
  ...more,
});

describe("lecture incrémentale", () => {
  const known = chat({ has_earlier: true, items: [item(1, says("a")), item(3, says("c"))] });

  test("ajoute, remplace et retire à leur place", () => {
    const next = merge(
      known,
      chat({ revision: 2, items: [item(2, says("b")), item(3, says("c2"))], removed: ["i1"] }),
    );
    expect(next.items.map(({ content }) => "text" in content && content.text)).toEqual(["b", "c2"]);
    expect(next.has_earlier).toBe(true);
    expect(next.revision).toBe(2);
  });

  test("garde les mêmes objets quand rien ne change", () => {
    const next = merge(known, chat({ revision: 2, busy: true }));
    expect(next.items).toBe(known.items);
    expect(next.busy).toBe(true);
  });

  test("repart de zéro si la conversation a changé", () => {
    const fresh = chat({ epoch: "f", items: [item(9, says("z"))] });
    expect(merge(known, fresh)).toBe(fresh);
    const full = chat({ full: true });
    expect(merge(known, full)).toBe(full);
  });
});

test("les gestes qui se suivent forment un bloc, avec le cumul par fichier", () => {
  const file = (added: number) => ({
    path: "a.ts",
    added,
    removed: 1,
    patch: "",
    truncated: false,
  });
  const steps = [
    item(2, tool({ files: [file(2)] })),
    item(3, { type: "reasoning", text: "…" }),
    item(4, tool({ files: [file(3)] })),
    item(5, tool({ state: "denied", files: [file(9)] })),
  ];
  const blocks = group([item(1, says("a")), ...steps, item(6, says("b"))]);
  expect(blocks.map(({ kind }) => kind)).toEqual(["item", "work", "item"]);
  const tools = steps.flatMap(({ content }) => (content.type === "tool" ? [content] : []));
  expect(touched(tools)).toEqual([{ path: "a.ts", added: 5, removed: 2 }]);
});

test("un différentiel est numéroté comme le fichier obtenu", () => {
  expect(lines("@@ -1,2 +10,2 @@\n a\n-b\n+c\n\\ No newline at end of file\n")).toEqual([
    { sign: "@", text: "", number: undefined },
    { sign: " ", text: "a", number: 10 },
    { sign: "-", text: "b", number: undefined },
    { sign: "+", text: "c", number: 11 },
  ]);
});

describe("Markdown", () => {
  test("blocs", () => {
    const blocks = parse(
      "# Titre\n\nUn\ndeux\n\n- a\n  - b\n- [x] c\n\n1. un\n2. deux\n\n| A | B |\n|---|--:|\n| 1 | 2 |\n\n> cité\n\n```ts\nconst a = 1;",
    );
    expect(blocks.map(({ type }) => type)).toEqual([
      "heading",
      "paragraph",
      "list",
      "list",
      "table",
      "quote",
      "code",
    ]);
    expect(blocks[2]).toMatchObject({
      start: undefined,
      items: [
        { blocks: [{ type: "paragraph", text: "a" }, { type: "list" }] },
        { checked: true, blocks: [{ type: "paragraph", text: "c" }] },
      ],
    });
    expect(blocks[4]).toMatchObject({ head: ["A", "B"], rows: [["1", "2"]] });
    // Encore en train d'arriver : c'est déjà un bloc de code.
    expect(blocks[6]).toMatchObject({ language: "ts", text: "const a = 1;" });
  });

  test("une image devient un lien, qu'elle ait un nom ou non", () => {
    const link = (text: string) => ({
      type: "link",
      href: "https://exemple.fr/a.png",
      children: [{ type: "text", text }],
    });
    expect(inline("voir ![](https://exemple.fr/a.png)")).toEqual([
      { type: "text", text: "voir " },
      link("Image"),
    ]);
    expect(inline("![image](https://exemple.fr/a.png)")).toEqual([link("Image")]);
    expect(inline('![Le panier](https://exemple.fr/a.png "vue")')).toEqual([
      link("Image : Le panier"),
    ]);
  });

  test("le texte reste du texte", () => {
    expect(inline("<b>a_b_c</b> 2 * 3 * 4")).toEqual([
      { type: "text", text: "<b>a_b_c</b> 2 * 3 * 4" },
    ]);
    expect(inline("**`x`** [ici](javascript:alert)")).toEqual([
      { type: "strong", children: [{ type: "code", text: "x" }] },
      { type: "text", text: " [ici](javascript:alert)" },
    ]);
    expect(inline("voir https://exemple.fr/a.")).toMatchObject([
      { type: "text", text: "voir " },
      { type: "link", href: "https://exemple.fr/a" },
      { type: "text", text: "." },
    ]);
  });

  test("la coloration ne perd aucun caractère", () => {
    const source = "const a = 'x'; // 12\n";
    const parts = tokens(source, "ts");
    expect(parts.map(({ text }) => text).join("")).toBe(source);
    expect(parts.flatMap(({ tone }) => tone ?? [])).toEqual(["keyword", "string", "comment"]);
  });
});

test("les commandes : d'abord celles qui commencent par ce qui est tapé", () => {
  const command = (name: string) => ({ name, terminal: false });
  const names = ["init", "commit", "compact"].map(command);
  expect(matching(names, "com").map(({ name }) => name)).toEqual(["commit", "compact"]);
  expect(matching(names, "mi").map(({ name }) => name)).toEqual(["commit"]);
});

describe("demandes", () => {
  const show = (content: ChatRequest["content"]) => {
    const reply = vi.fn(() => Promise.resolve());
    render(
      <QueryClientProvider client={client}>
        <Request
          request={{ id: "r", at_ms: 0, agent_id: null, content }}
          tool="Claude Code"
          position={undefined}
          agents={[]}
          onReply={reply}
        />
      </QueryClientProvider>,
    );
    return reply;
  };
  const settle = () => new Promise((resolve) => setTimeout(resolve, 480));
  const question = (id: string, multiple: boolean) => ({
    id,
    question: `${id} ?`,
    multiple,
    free_text: true,
    secret: false,
    options: [{ label: "A" }, { label: "B" }, { label: "C" }],
  });

  test("se répondent au clavier, choix simple puis choix multiple avec texte libre", async () => {
    const reply = show({
      type: "questions",
      questions: [question("un", false), question("deux", true)],
    });
    // Une frappe déjà partie ne répond pas à une question qui vient d'apparaître.
    await userEvent.keyboard("1");
    expect(screen.getByRole("radio", { name: /A/ }).getAttribute("aria-checked")).toBe("false");
    await settle();
    await userEvent.keyboard("2{Enter}");
    expect(await screen.findByText("deux ?")).toBeTruthy();
    await userEvent.keyboard("13");
    await userEvent.type(screen.getByRole("textbox"), "D");
    await userEvent.click(screen.getByRole("button", { name: "Envoyer la réponse" }));
    expect(reply).toHaveBeenCalledWith(
      { type: "answers", answers: { un: ["B"], deux: ["A", "C", "D"] } },
      expect.anything(),
    );
  });

  test("une réponse libre remplace le choix simple", async () => {
    const reply = show({ type: "questions", questions: [question("un", false)] });
    await settle();
    await userEvent.keyboard("1");
    await userEvent.type(screen.getByRole("textbox"), "autre");
    expect(screen.getByRole("radio", { name: /A/ }).getAttribute("aria-checked")).toBe("false");
    await userEvent.keyboard("{Enter}");
    expect(reply).toHaveBeenCalledWith(
      { type: "answers", answers: { un: ["autre"] } },
      expect.anything(),
    );
  });

  test("un refus peut dire quoi faire à la place", async () => {
    const reply = show({
      type: "approval",
      choices: [
        { id: "oui", effect: "allow_once" },
        { id: "non", effect: "deny" },
      ],
      tool: tool({
        name: "Bash",
        action: "command",
        subject: "rm -r x",
        state: "running",
      }) as ChatTool,
    });
    await settle();
    await userEvent.keyboard("2");
    expect(reply).not.toHaveBeenCalled();
    await userEvent.keyboard("garde-le{Enter}");
    expect(reply).toHaveBeenCalledWith(
      { type: "choice", id: "non", message: "garde-le" },
      expect.anything(),
    );
  });
});
