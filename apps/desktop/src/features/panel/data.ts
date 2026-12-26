import { useQueries, useQuery } from "@tanstack/react-query";
import type { Server, Session } from "@/lib/api";
import { api, useLinks } from "@/lib/server";
import { call, type Failure } from "@/lib/transport";

export interface Entry {
  server: Server;
  session: Session;
}

export type Group = "asking" | "working" | "done" | "recent";
export const GROUPS: Group[] = ["asking", "working", "done", "recent"];

/** Ce que rend `pulse` : les sessions qui ont quelque chose à dire. */
interface Pulse {
  lines: { server: string; session: string; mood: "asking" | "working" | "done" | "idle" }[];
}

const keyOf = (server: string, session: string) => `${server} ${session}`;

/** Ce qui presse d'abord, puis ce qui avance, ce qui a fini et le reste, le plus récent en tête. */
export function arrange(entries: Entry[], pulse: Pulse | undefined): Record<Group, Entry[]> {
  const moods = new Map(
    pulse?.lines.map((line) => [keyOf(line.server, line.session), line.mood]) ?? [],
  );
  const groups: Record<Group, Entry[]> = { asking: [], working: [], done: [], recent: [] };
  const latest = [...entries].sort(
    (a, b) => (b.session.last_activity_ms ?? 0) - (a.session.last_activity_ms ?? 0),
  );
  for (const entry of latest) {
    const { server, session } = entry;
    const mood = moods.get(keyOf(server.id, session.id));
    const running = session.state === "running";
    if (running && session.waiting) groups.asking.push(entry);
    // La liste lue ici peut dater de quelques secondes de moins que la barre de menus, et inversement.
    else if (running && (session.working || mood === "working")) groups.working.push(entry);
    else if (running && mood === "done") groups.done.push(entry);
    else groups.recent.push(entry);
  }
  return groups;
}

export function useSessionsOf(servers: Server[]) {
  const links = useLinks();
  return useQueries({
    queries: servers.map(({ id }) => ({
      // La clé de la grande fenêtre : les événements de l'agent la relisent.
      queryKey: [id, "sessions", "/v1/sessions"],
      queryFn: () => api<Session[]>(id, "GET", "/v1/sessions"),
      enabled: links[id]?.state === "online",
      refetchInterval: 8000,
    })),
    combine: (lists) => ({
      // D'un serveur hors ligne, on ne sait plus rien : ses sessions ne sont pas montrées.
      entries: servers.flatMap((server, index) =>
        links[server.id]?.state === "online"
          ? (lists[index]?.data ?? []).map((session): Entry => ({ server, session }))
          : [],
      ),
      pending: servers.some((server, index) => {
        const state = links[server.id]?.state ?? "connecting";
        return state === "connecting" || (state === "online" && lists[index]?.isPending);
      }),
      offline: servers.filter((server) => links[server.id]?.state === "offline"),
    }),
  });
}

export const usePulse = () =>
  useQuery<Pulse, Failure>({
    queryKey: ["pulse"],
    queryFn: () => call<Pulse>("pulse"),
    staleTime: 0,
    refetchInterval: 3000,
  });
