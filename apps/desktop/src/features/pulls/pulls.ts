import type { Pull, PullDetail, Pulls, Schemas } from "@/lib/api";
import { api, client, useApi } from "@/lib/server";

const LIST = "/v1/pulls";
const MINUTE = 60_000;

/** Pull requests ouvertes de tous les projets. L'agent ne relit GitHub qu'une fois par minute. */
export function usePulls(server: string, refetchInterval = 5 * MINUTE) {
  const query = useApi<Pulls>(server, "pulls", LIST, { refetchInterval });
  const refresh = async () => {
    const data = await api<Pulls>(server, "GET", `${LIST}?fresh=true`);
    client.setQueryData([server, "pulls", LIST], data);
  };
  return { ...query, refresh };
}

export const usePull = (server: string, project: string, number: number) =>
  useApi<PullDetail>(server, "pulls", `/v1/projects/${project}/pulls/${number}`, {
    refetchInterval: MINUTE,
  });

export const reread = (server: string) => client.invalidateQueries({ queryKey: [server, "pulls"] });

/** Une pull request et le projet du serveur où la retrouver. */
export interface Found {
  pull: Pull;
  project: string;
  repository: string;
}

export interface Groups {
  /** Une relecture est demandée au compte connecté. */
  asked: Found[];
  mine: Found[];
  others: Found[];
}

export function group(pulls: Pulls | undefined, project?: string): Groups {
  const groups: Groups = { asked: [], mine: [], others: [] };
  for (const repository of pulls?.repositories ?? []) {
    const home = project
      ? repository.projects.find((id) => id === project)
      : repository.projects[0];
    if (!home) continue;
    for (const pull of repository.pulls) {
      const into = pull.mine ? groups.mine : pull.asked ? groups.asked : groups.others;
      into.push({ pull, project: home, repository: repository.name });
    }
  }
  const latest = (a: Found, b: Found) => (b.pull.updated_at_ms ?? 0) - (a.pull.updated_at_ms ?? 0);
  for (const list of Object.values(groups) as Found[][]) list.sort(latest);
  return groups;
}

export type Standing =
  | "merged"
  | "closed"
  | "draft"
  | "conflict"
  | "failed"
  | "changes"
  | "running"
  | "expected"
  | "approved"
  | "clear"
  | "unknown";

/** Où en est une pull request, en un mot : ce qui bloque passe avant le reste. */
export function standing(pull: Pull): Standing {
  if (pull.state !== "open") return pull.state;
  if (pull.draft) return "draft";
  if (pull.conflict) return "conflict";
  if (pull.checks === "failed") return "failed";
  if (pull.decision === "changes_requested") return "changes";
  if (pull.checks === "running") return "running";
  if (pull.decision === "required") return "expected";
  // GitHub n'a pas fini son calcul : ne rien promettre.
  if (pull.conflict === null) return "unknown";
  return pull.decision === "approved" ? "approved" : "clear";
}

export type Tone = "warn" | "ok" | undefined;

export const toneOf = (stand: Standing): Tone =>
  stand === "conflict" || stand === "failed" || stand === "changes"
    ? "warn"
    : stand === "approved" || stand === "merged"
      ? "ok"
      : undefined;

/** GitHub accepterait cette fusion maintenant, de la part de ce compte. */
export const mergeable = (pull: PullDetail): boolean =>
  pull.state === "open" &&
  pull.can_merge &&
  !pull.merge_pending &&
  pull.methods.length > 0 &&
  (pull.merge === "ready" || pull.merge === "unstable");

/** Une personne au moins a approuvé la version affichée. */
export const approved = (pull: PullDetail): boolean =>
  pull.opinions.some(({ verdict, outdated }) => verdict === "approve" && !outdated);

export type Remark =
  | ({ kind: "comment" } & Schemas["PullComment"])
  | ({ kind: "review" } & Schemas["PullReview"])
  | ({ kind: "thread"; at_ms: number | null } & Schemas["PullThread"]);

/** Toute la discussion dans l'ordre. Les échanges réglés sont à part. */
export function discussion(pull: PullDetail): { open: Remark[]; settled: Remark[] } {
  const threads = pull.threads.map((thread): Remark => ({
    kind: "thread",
    at_ms: thread.comments[0]?.at_ms ?? null,
    ...thread,
  }));
  const settled = (remark: Remark) => remark.kind === "thread" && remark.resolved;
  const all = [
    ...pull.comments_list.map((comment): Remark => ({ kind: "comment", ...comment })),
    ...pull.reviews.map((review): Remark => ({ kind: "review", ...review })),
    ...threads,
  ].sort((a, b) => (a.at_ms ?? 0) - (b.at_ms ?? 0));
  return {
    open: all.filter((remark) => !settled(remark)),
    settled: all.filter(settled),
  };
}

const IMAGE = /(```[\s\S]*?(?:```|$)|`[^`\n]*`)|<img\b[^>]*>/gi;

const HTML =
  /(```[\s\S]*?(?:```|$)|`[^`\n]*`)|<!--[\s\S]*?(?:-->|$)|(<br\s*\/?>)|<\/?(?:details|summary|sub|sup|picture|source|img|p|div|span|a|b|i|u|strong|em|kbd|table|thead|tbody|tr|td|th|h[1-6]|ul|ol|li|hr|center|font)\b[^>]*>/gi;

/** Texte écrit sur GitHub, sans les balises que Relay n'interprète pas. Le code reste tel quel. */
export const readable = (body: string): string =>
  body
    // GitHub écrit en HTML les captures collées : sans cela, elles disparaîtraient avec les balises.
    .replace(IMAGE, (tag, code?: string) => {
      const part = (name: string) =>
        new RegExp(`\\b${name}\\s*=\\s*["']([^"']*)`, "i").exec(tag)?.[1];
      const src = part("src");
      return code ?? (src ? `![${(part("alt") ?? "").replace(/[[\]]/g, "")}](${src})` : "");
    })
    .replace(HTML, (_, code?: string, line?: string) => code ?? (line ? "\n" : ""))
    .replace(/\n{3,}/g, "\n\n")
    .trim();
