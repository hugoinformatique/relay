/*
 * Le Markdown qu'écrivent les agents, lu en blocs. Pas de HTML : tout ce qui n'est pas reconnu reste
 * du texte. Un bloc de code encore ouvert, pendant que la réponse arrive, est déjà un bloc de code.
 */

import { t } from "@/lib/text";

export type Inline =
  | { type: "text"; text: string }
  | { type: "code"; text: string }
  | { type: "strong" | "em" | "strike"; children: Inline[] }
  | { type: "link"; href: string; children: Inline[] };

export interface ListItem {
  checked: boolean | undefined;
  blocks: Block[];
}

export type Block =
  | { type: "heading"; level: number; text: string }
  | { type: "paragraph"; text: string }
  | { type: "code"; language: string; text: string }
  | { type: "list"; start: number | undefined; items: ListItem[] }
  | { type: "quote"; blocks: Block[] }
  | { type: "table"; head: string[]; rows: string[][]; align: ("left" | "right" | "center")[] }
  | { type: "rule" };

const FENCE = /^(\s*)(`{3,}|~{3,})\s*([\w+#.-]*)/;
const HEADING = /^#{1,6}\s+(.+?)\s*#*$/;
const RULE = /^\s*([-*_])(\s*\1){2,}\s*$/;
const ITEM = /^(\s*)([-*+]|\d{1,9}[.)])\s+(.*)$/;
const DIVIDER = /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/;

const cells = (line: string) =>
  line
    .trim()
    .replace(/^\||\|$/g, "")
    .split(/(?<!\\)\|/)
    .map((cell) => cell.trim().replaceAll("\\|", "|"));

const indent = (line: string) => line.length - line.trimStart().length;

export function parse(source: string): Block[] {
  return read(source.replaceAll("\r\n", "\n").replaceAll("\t", "    ").split("\n"));
}

function read(lines: string[]): Block[] {
  const blocks: Block[] = [];
  let at = 0;
  const line = () => lines[at] ?? "";
  while (at < lines.length) {
    if (!line().trim()) {
      at++;
      continue;
    }
    const fence = FENCE.exec(line());
    if (fence) {
      const [, margin = "", mark = "", language = ""] = fence;
      const body: string[] = [];
      at++;
      while (at < lines.length && !line().trim().startsWith(mark)) {
        body.push(line().startsWith(margin) ? line().slice(margin.length) : line().trimStart());
        at++;
      }
      at++;
      blocks.push({ type: "code", language, text: body.join("\n") });
      continue;
    }
    const heading = HEADING.exec(line());
    if (heading?.[1]) {
      blocks.push({ type: "heading", level: line().indexOf(" "), text: heading[1] });
      at++;
      continue;
    }
    if (RULE.test(line())) {
      blocks.push({ type: "rule" });
      at++;
      continue;
    }
    if (line().trimStart().startsWith(">")) {
      const body: string[] = [];
      while (at < lines.length && line().trimStart().startsWith(">")) {
        body.push(line().trimStart().replace(/^>\s?/, ""));
        at++;
      }
      blocks.push({ type: "quote", blocks: read(body) });
      continue;
    }
    if (line().includes("|") && DIVIDER.test(lines[at + 1] ?? "") && lines[at + 1]?.includes("-")) {
      const head = cells(line());
      const align = cells(lines[at + 1] ?? "").map((cell) =>
        cell.endsWith(":") ? (cell.startsWith(":") ? "center" : "right") : "left",
      );
      if (align.length === head.length) {
        at += 2;
        const rows: string[][] = [];
        while (at < lines.length && line().includes("|") && line().trim()) {
          rows.push(cells(line()));
          at++;
        }
        blocks.push({ type: "table", head, rows, align });
        continue;
      }
    }
    if (ITEM.test(line())) {
      blocks.push(list());
      continue;
    }
    const body: string[] = [];
    while (at < lines.length && line().trim() && !(body.length > 0 && interrupts(line()))) {
      body.push(line().trim());
      at++;
    }
    blocks.push({ type: "paragraph", text: body.join("\n") });
  }
  return blocks;

  function list(): Block {
    const first = ITEM.exec(line());
    const base = indent(line());
    const ordered = /\d/.test(first?.[2] ?? "");
    const items: ListItem[] = [];
    while (at < lines.length) {
      const found = ITEM.exec(line());
      if (!found || indent(line()) !== base || /\d/.test(found[2] ?? "") !== ordered) break;
      let [, , , text = ""] = found;
      const task = /^\[([ xX])\]\s+/.exec(text);
      if (task) text = text.slice(task[0].length);
      const body = [text];
      const inner = base + (found[2]?.length ?? 1) + 1;
      at++;
      while (at < lines.length) {
        const blank = !line().trim();
        const next = lines[at + 1] ?? "";
        if (blank && !(next.trim() && indent(next) > base)) break;
        if (!blank && indent(line()) <= base && (ITEM.test(line()) || interrupts(line()))) break;
        // Une ligne vide suivie d'un texte sans retrait termine la liste.
        if (!blank && indent(line()) <= base && !lines[at - 1]?.trim()) break;
        body.push(line().slice(Math.min(indent(line()), inner)));
        at++;
      }
      items.push({ checked: task ? task[1] !== " " : undefined, blocks: read(body) });
      // Une ligne vide entre deux éléments ne coupe pas la liste.
      if (
        !line().trim() &&
        ITEM.test(lines[at + 1] ?? "") &&
        indent(lines[at + 1] ?? "") === base
      ) {
        at++;
      }
    }
    return {
      type: "list",
      start: ordered ? Number.parseInt(first?.[2] ?? "1", 10) : undefined,
      items,
    };
  }
}

const interrupts = (line: string) =>
  FENCE.test(line) ||
  HEADING.test(line) ||
  RULE.test(line) ||
  /^\s*>/.test(line) ||
  ITEM.test(line);

const INLINE = [
  { type: "code", at: /(`+)([\s\S]*?[^`])\1(?!`)/ },
  { type: "image", at: /!\[([^\]]*)\]\((https?:\/\/[^\s)]+)(?:\s+"[^"]*")?\)/ },
  { type: "link", at: /\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/ },
  { type: "url", at: /https?:\/\/[^\s<>()`"]+[^\s<>()`".,;:!?]/ },
  { type: "strong", at: /\*\*(?=\S)([\s\S]*?\S)\*\*/ },
  { type: "strike", at: /~~(?=\S)([\s\S]*?\S)~~/ },
  {
    type: "em",
    at: /(?<![\w*])\*(?=[^\s*])([^*]*?[^\s*])\*(?![\w*])|(?<!\w)_(?=\S)([^_]*?\S)_(?!\w)/,
  },
] as const;

/** Le premier motif rencontré l'emporte ; ce qu'il entoure se lit à son tour. */
export function inline(source: string): Inline[] {
  const found = INLINE.flatMap(({ type, at }) => {
    const match = at.exec(source);
    return match ? [{ type, match }] : [];
  }).sort((a, b) => a.match.index - b.match.index)[0];
  if (!found) return source ? [{ type: "text", text: source }] : [];
  const { type, match } = found;
  const [whole, first = "", second = ""] = match;
  const node = (): Inline => {
    if (type === "code") return { type, text: second };
    if (type === "link") return { type, href: second, children: inline(first) };
    // Une image n'est pas chargée : elle vient d'ailleurs. Son lien l'ouvre dans le navigateur.
    if (type === "image")
      return {
        type: "link",
        href: second,
        children: [{ type: "text", text: t.chat.image(first) }],
      };
    if (type === "url")
      return { type: "link", href: whole, children: [{ type: "text", text: whole }] };
    return { type, children: inline(first || second) };
  };
  const before = source.slice(0, match.index);
  return [
    ...(before ? [{ type: "text", text: before } as const] : []),
    node(),
    ...inline(source.slice(match.index + whole.length)),
  ];
}

export type Tone = "comment" | "string" | "number" | "keyword";

const WORDS =
  "abstract as async await break case catch class const continue def default defer del do elif else enum export extends extern false final finally fn for from func function go if impl implements import in instanceof interface is lambda let loop match mod module move mut new nil none not null of or package pass pub raise ref return select self static struct super switch template this throw trait true try type typeof undefined union unsafe use val var void where while with yield and begin end then fi done esac local echo sudo SELECT FROM WHERE INSERT UPDATE DELETE CREATE TABLE JOIN ORDER BY GROUP AND OR NOT NULL True False None".split(
    " ",
  );
const HASH =
  /^(py|python|sh|bash|zsh|shell|console|rb|ruby|ya?ml|toml|dockerfile|make|makefile|r|conf|ini|env)$/i;

/** Coloration sobre et commune à tous les langages : commentaires, textes, nombres et mots-clés. */
export function tokens(text: string, language: string): { text: string; tone: Tone | undefined }[] {
  if (!language || /^(text|txt|plain|output|diff|patch)$/i.test(language)) {
    return [{ text, tone: undefined }];
  }
  const comment = HASH.test(language)
    ? "(?<=^|\\s)#.*"
    : "\\/\\/.*|\\/\\*[\\s\\S]*?\\*\\/|<!--[\\s\\S]*?-->";
  const pattern = new RegExp(
    `(${comment})|("(?:\\\\.|[^"\\\\\\n])*"|'(?:\\\\.|[^'\\\\\\n])*'|\`(?:\\\\.|[^\`\\\\])*\`)|(\\b\\d[\\d_.]*\\b)|(\\b(?:${WORDS.join("|")})\\b)`,
    "gm",
  );
  const parts: { text: string; tone: Tone | undefined }[] = [];
  let last = 0;
  for (const match of text.matchAll(pattern)) {
    if (match.index > last) parts.push({ text: text.slice(last, match.index), tone: undefined });
    const tone = match[1] ? "comment" : match[2] ? "string" : match[3] ? "number" : "keyword";
    parts.push({ text: match[0], tone });
    last = match.index + match[0].length;
  }
  if (last < text.length) parts.push({ text: text.slice(last), tone: undefined });
  return parts;
}
