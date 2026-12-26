import { useCallback, useState } from "react";
import type { Project, Session, SessionKind } from "@/lib/api";

export type View =
  | { kind: "home" }
  | { kind: "session"; id: string }
  | { kind: "project"; id: string }
  /** Modifications à relire, dans le projet ou dans la copie d'une session. */
  | { kind: "review"; project: string; folder?: string; session?: string }
  | { kind: "today" }
  | { kind: "routines" }
  /** Pull requests, ou tickets des mêmes dépôts. */
  | { kind: "pulls"; tab?: "issues" }
  | { kind: "pull"; project: string; number: number }
  | { kind: "issue"; project: string; number: number }
  | { kind: "usage" }
  | { kind: "library" }
  | { kind: "config" }
  | { kind: "services" }
  | { kind: "settings" };

/** Une même session se lit en conversation ou dans son terminal. */
export type Mode = "chat" | "terminal";

/** Seuls ces outils ont un chat ; les autres vivent dans leur terminal. */
export const chats = (kind: SessionKind): kind is "claude" | "codex" =>
  kind === "claude" || kind === "codex";

export interface Layout {
  /** Sessions ouvertes en onglets. Fermer un onglet laisse la session vivre sur le serveur. */
  tabs: string[];
  view: View;
  sidebar: boolean;
  inspector: boolean;
  /** Dernier mode choisi : celui des prochaines sessions. */
  mode: Mode;
  /** Mode des sessions déjà ouvertes, quand il a été choisi. */
  modes: Record<string, Mode>;
}

const INITIAL: Layout = {
  tabs: [],
  view: { kind: "home" },
  sidebar: true,
  inspector: true,
  mode: "chat",
  modes: {},
};

function load(server: string): Layout {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(`relay:layout:${server}`) ?? "null");
    return saved ? { ...INITIAL, ...saved } : INITIAL;
  } catch {
    return INITIAL;
  }
}

export function useLayout(server: string) {
  const [layout, setLayout] = useState(() => load(server));
  const change = useCallback(
    (next: (layout: Layout) => Layout) => {
      setLayout((current) => {
        const value = next(current);
        localStorage.setItem(`relay:layout:${server}`, JSON.stringify(value));
        return value;
      });
    },
    [server],
  );
  return [layout, change] as const;
}

/** Prépare l'écran d'un serveur qui n'est pas affiché : il s'ouvrira sur `view`. */
export function reveal(server: string, view: View, mode?: Mode | null): void {
  let layout = show(load(server), view);
  if (mode && view.kind === "session") layout = inMode(layout, view.id, mode);
  localStorage.setItem(`relay:layout:${server}`, JSON.stringify(layout));
}

export function show(layout: Layout, view: View): Layout {
  const tabs =
    view.kind === "session" && !layout.tabs.includes(view.id)
      ? [...layout.tabs, view.id]
      : layout.tabs;
  return { ...layout, tabs, view };
}

/** Ferme un onglet et montre son voisin, ou l'accueil s'il n'y en a plus. */
export function closeTab(layout: Layout, id: string): Layout {
  const at = layout.tabs.indexOf(id);
  const tabs = layout.tabs.filter((tab) => tab !== id);
  if (layout.view.kind !== "session" || layout.view.id !== id) return { ...layout, tabs };
  const next = tabs[Math.min(at, tabs.length - 1)];
  return { ...layout, tabs, view: next ? { kind: "session", id: next } : { kind: "home" } };
}

/** Un terminal simple n'a pas de conversation. */
export function modeOf(layout: Layout, session: Session): Mode {
  return chats(session.kind) ? (layout.modes[session.id] ?? layout.mode) : "terminal";
}

/** Montre la session en chat, sans changer le mode des prochaines. */
export function inChat(layout: Layout, id: string): Layout {
  return inMode(layout, id, "chat");
}

export function inMode(layout: Layout, id: string, mode: Mode): Layout {
  return { ...layout, modes: { ...layout.modes, [id]: mode } };
}

export function setMode(layout: Layout, id: string, mode: Mode): Layout {
  // Seules les sessions encore ouvertes en onglet gardent leur mode.
  const kept = Object.entries(layout.modes).filter(([known]) => layout.tabs.includes(known));
  return { ...layout, mode, modes: { ...Object.fromEntries(kept), [id]: mode } };
}

/** Onglet voisin, en boucle. */
export function stepTab(layout: Layout, step: 1 | -1): Layout {
  const { tabs, view } = layout;
  if (tabs.length === 0) return layout;
  const at = view.kind === "session" ? tabs.indexOf(view.id) : step === 1 ? -1 : 0;
  const id = tabs[(at + step + tabs.length) % tabs.length];
  return id ? show(layout, { kind: "session", id }) : layout;
}

/** Ce que la session est en train de faire, sinon son nom. */
export function labelOf(session: Session): string {
  return session.title ?? session.name;
}

/** Projet qui contient un dossier : le plus profond l'emporte. */
export function projectOf(path: string, projects: Project[] | undefined): Project | undefined {
  return projects
    ?.filter((project) => path === project.path || path.startsWith(`${project.path}/`))
    .sort((left, right) => right.path.length - left.path.length)[0];
}

/** Projet d'une session. Une copie de travail est rangée ailleurs, mais compte pour son projet. */
export function homeOf(
  session: Pick<Session, "cwd" | "project_path">,
  projects: Project[] | undefined,
): Project | undefined {
  const source = session.project_path ? projectOf(session.project_path, projects) : undefined;
  return source ?? projectOf(session.cwd, projects);
}

export interface Family {
  session: Session;
  /** Les agents qu'elle dirige. */
  team: Session[];
}

/** Chaque session avec son équipe. Un agent dont la tête est fermée ou ailleurs se lit seul. */
export function families(sessions: Session[]): Family[] {
  const known = new Set(sessions.map((session) => session.id));
  return sessions
    .filter(({ lead }) => !lead || !known.has(lead))
    .map((session) => ({ session, team: sessions.filter(({ lead }) => lead === session.id) }));
}

/** Une sortie récente vaut activité. L'agent relève l'activité toutes les quelques secondes. */
export function isActive(session: Session, now = Date.now()): boolean {
  return (
    session.state === "running" &&
    session.last_activity_ms != null &&
    now - session.last_activity_ms < 12_000
  );
}
