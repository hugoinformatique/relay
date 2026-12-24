import type { Port, Project } from "@/lib/api";
import { useAction, useApi, useLink } from "@/lib/server";
import { call, transport, type Failure } from "@/lib/transport";

/** Rien n'annonce qu'une app démarre ou s'arrête : tant que la fenêtre est visible, on relit. */
const LIVE = { refetchInterval: 5000 };

export interface Apps {
  /** Vide hors ligne : rien ne dit que ces apps tournent encore. */
  list: Port[];
  open: (port: Port) => void;
  /** Celle qui s'ouvre. */
  opening: Port | undefined;
  error: Failure | null;
  reset: () => void;
}

/** Les apps en développement sur le serveur, et de quoi les ouvrir dans le navigateur du Mac. */
export function useApps(server: string): Apps {
  const online = useLink(server).state === "online";
  const { data } = useApi<Port[]>(server, "ports", "/v1/ports", LIVE);
  const action = useAction(async ({ host, port }: Port) => {
    const { url } = await call<{ url: string }>("port_open", { server, host, port });
    await (await transport()).openUrl(url);
  });
  return {
    list: online ? (data ?? []) : [],
    open: action.mutate,
    opening: action.isPending ? action.variables : undefined,
    error: action.error,
    reset: action.reset,
  };
}

/** Un worktree se reconnaît à sa branche, à défaut à son dossier. */
export const placeOf = (port: Port): string =>
  port.branch ?? port.folder.slice(port.folder.lastIndexOf("/") + 1);

/** Le dossier principal d'abord, puis chaque worktree ; dans un même dossier, la page avant l'API. */
export function appsOf(list: Port[], project: Project): Port[] {
  const elsewhere = (port: Port) => Number(port.folder !== project.path);
  return list
    .filter((port) => port.project_id === project.id)
    .sort(
      (a, b) =>
        elsewhere(a) - elsewhere(b) ||
        placeOf(a).localeCompare(placeOf(b), "fr", { numeric: true }) ||
        Number(b.page) - Number(a.page) ||
        a.port - b.port,
    );
}

export const appsIn = (list: Port[], project: Project, folder: string): Port[] =>
  appsOf(list, project).filter((port) => port.folder === folder);
