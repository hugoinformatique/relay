import type { ChatItem, ChatTool } from "@/lib/api";

export type Block =
  { kind: "item"; key: string; item: ChatItem } | { kind: "work"; key: string; steps: ChatItem[] };

const isStep = ({ content }: ChatItem) => content.type === "tool" || content.type === "reasoning";

/** Les outils et raisonnements qui se suivent forment un seul bloc de travail. */
export function group(items: ChatItem[]): Block[] {
  const blocks: Block[] = [];
  for (const item of items) {
    const last = blocks.at(-1);
    if (!isStep(item)) blocks.push({ kind: "item", key: item.id, item });
    else if (last?.kind === "work") last.steps.push(item);
    else blocks.push({ kind: "work", key: item.id, steps: [item] });
  }
  return blocks;
}

export const toolsOf = (steps: ChatItem[]): ChatTool[] =>
  steps.flatMap(({ content }) => (content.type === "tool" ? [content] : []));

export interface Touched {
  path: string;
  added: number;
  removed: number;
}

/** Fichiers modifiés par un bloc, un par chemin, avec le cumul des lignes. */
export function touched(tools: ChatTool[]): Touched[] {
  const files = new Map<string, Touched>();
  for (const tool of tools) {
    if (tool.state !== "done") continue;
    for (const { path, added, removed } of tool.files) {
      const known = files.get(path);
      files.set(path, {
        path,
        added: (known?.added ?? 0) + added,
        removed: (known?.removed ?? 0) + removed,
      });
    }
  }
  return [...files.values()];
}

/** Du premier au dernier geste, si les dates sont connues. */
export function spent(steps: ChatItem[]): number | undefined {
  const first = steps[0]?.at_ms;
  const last = steps.at(-1);
  if (first == null || last?.at_ms == null) return undefined;
  const tail = last.content.type === "tool" ? (last.content.duration_ms ?? 0) : 0;
  return last.at_ms + tail - first;
}
