import {
  QueryClient,
  useMutation,
  useQuery,
  type UseMutationResult,
  type UseQueryResult,
} from "@tanstack/react-query";
import { useSyncExternalStore } from "react";
import type { AppState, Job, Schemas } from "./api";
import { call, transport, type CoreEvent, type Failure, type LinkStatus } from "./transport";

type Topic = Schemas["Topic"];

export const client = new QueryClient({
  defaultOptions: {
    queries: {
      // L'agent signale chaque changement : inutile de redemander sans raison.
      staleTime: Infinity,
      gcTime: 30 * 60_000,
      refetchOnWindowFocus: false,
      retry: (count, error) => {
        const { code } = error as Failure;
        // Un gros dépôt se télécharge plus longtemps qu'une requête : on redemande où il en est.
        return (code === "unreachable" && count < 2) || (code === "bank_slow" && count < 5);
      },
    },
  },
});

// --- Petit magasin pour ce qui arrive par événements.

function store<T>(initial: T) {
  let value = initial;
  const listeners = new Set<() => void>();
  return {
    get: () => value,
    set: (next: T) => {
      value = next;
      for (const listener of listeners) listener();
    },
    subscribe: (listener: () => void) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

const links = store<Record<string, LinkStatus>>({});
const jobs = store<Record<string, Job>>({});

const CONNECTING: LinkStatus = { state: "connecting" };

export function useLink(server: string): LinkStatus {
  return useSyncExternalStore(links.subscribe, () => links.get()[server] ?? CONNECTING);
}

export const useLinks = (): Record<string, LinkStatus> =>
  useSyncExternalStore(links.subscribe, links.get);

/** Tâche en cours ou terminée, d'après les événements puis d'après l'agent. */
export function useJob(server: string, id: string | undefined): Job | undefined {
  const live = useSyncExternalStore(jobs.subscribe, () => (id ? jobs.get()[id] : undefined));
  const { data } = useQuery({
    queryKey: [server, "job", id],
    queryFn: () => api<Job>(server, "GET", `/v1/jobs/${id}`),
    enabled: id !== undefined,
  });
  return live ?? data;
}

type ChatListener = (server: string, session: string | undefined) => void;
const chats = new Set<ChatListener>();

/** Prévient qu'une conversation a changé, ou toutes si `session` manque : liaison revenue. */
export function onChat(listener: ChatListener): () => void {
  chats.add(listener);
  return () => chats.delete(listener);
}

function chatChanged(server: string, session?: string) {
  for (const listener of chats) listener(server, session);
}

/**
 * Relit ce qui a changé. Une première lecture déjà partie peut dater d'avant le changement, et rien ne
 * la relancerait : on la laisse finir, puis on relit.
 */
function refresh(queryKey: string[]) {
  for (const query of client.getQueryCache().findAll({ queryKey, fetchStatus: "fetching" })) {
    if (query.state.data !== undefined) continue;
    const again = () => client.invalidateQueries({ queryKey: query.queryKey, exact: true });
    void query.promise?.then(again, again);
  }
  void client.invalidateQueries({ queryKey });
}

let asleep = false;
const missed = new Set<string>();

/** Page cachée : ce que disent les agents ne fait rien relire, jusqu'au réveil, qui rattrape tout. */
export function doze(sleeping: boolean): void {
  asleep = sleeping;
  if (sleeping) return;
  for (const server of missed) handle({ type: "agent", server, event: { type: "resync" } });
  missed.clear();
}

export function handle(event: CoreEvent): void {
  if (asleep && event.type === "agent") {
    missed.add(event.server);
    return;
  }
  if (event.type === "link") {
    links.set({ ...links.get(), [event.server]: event.status });
    if (event.status.state === "online") chatChanged(event.server);
  } else if (event.type === "agent") {
    const change = event.event;
    if (change.type === "job") {
      jobs.set({ ...jobs.get(), [change.job.id]: change.job });
    } else if (change.type === "changed" && change.topic === "chat") {
      chatChanged(event.server, change.id ?? undefined);
    } else {
      if (change.type !== "changed") chatChanged(event.server);
      const topic = change.type === "changed" ? [change.topic] : [];
      refresh([event.server, ...topic]);
    }
  }
}

let listening = false;

/** À appeler une fois, avant l'affichage. */
export async function listen(): Promise<void> {
  if (listening) return;
  listening = true;
  (await transport()).onEvent(handle);
}

// --- Accès aux données

export function api<T>(server: string, method: string, path: string, body?: object): Promise<T> {
  return call<T>("api", { server, method, path, body });
}

export function useAppState(): UseQueryResult<AppState, Failure> {
  return useQuery<AppState, Failure>({
    queryKey: ["state"],
    queryFn: () => call<AppState>("state"),
  });
}

export function refreshState(): Promise<void> {
  return client.invalidateQueries({ queryKey: ["state"] });
}

/** Lit une route de l'agent, puis la relit quand il signale un changement de `topic`. */
export function useApi<T>(
  server: string,
  topic:
    Topic | "config" | "health" | "library" | "needs" | "ports" | "pulls" | "security" | "voice",
  path: string | null,
  options: { refetchInterval?: number; refetchOnMount?: "always" } = {},
): UseQueryResult<T, Failure> {
  const online = useLink(server).state === "online";
  return useQuery<T, Failure>({
    queryKey: [server, topic, path],
    queryFn: () => api<T>(server, "GET", path ?? ""),
    enabled: online && path !== null,
    ...options,
  });
}

/** Action sur l'agent. Les listes se rafraîchissent par ses événements. */
export function useAction<Input, Output>(
  action: (input: Input) => Promise<Output>,
): UseMutationResult<Output, Failure, Input> {
  return useMutation<Output, Failure, Input>({ mutationFn: action });
}
