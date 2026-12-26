import type { Schemas } from "./api";

/** Échec transmis par le cœur Rust. Le texte affiché vient du catalogue, d'après `code`. */
export class Failure extends Error {
  readonly code: string;
  readonly detail: string | undefined;

  constructor(code: string, detail?: string) {
    super(detail ? `${code} (${detail})` : code);
    this.name = "Failure";
    this.code = code;
    this.detail = detail;
  }

  static from(error: unknown): Failure {
    if (error instanceof Failure) return error;
    if (typeof error === "object" && error !== null && "code" in error) {
      const { code, detail } = error as { code: string; detail?: string };
      return new Failure(code, detail);
    }
    return new Failure("unexpected", String(error));
  }
}

export type Via = "tailscale" | "tunnel";

export type LinkStatus =
  | { state: "connecting" }
  | { state: "online"; via: Via }
  | { state: "offline"; failure: { code: string; detail?: string }; retrying: boolean };

export type SetupState = "running" | "done" | "undone";

export type CoreEvent =
  | { type: "setup"; server: string; step: string; state: SetupState }
  | { type: "link"; server: string; status: LinkStatus }
  | { type: "agent"; server: string; event: Schemas["Event"] }
  /** Émis par le menu de l'app. */
  | { type: "menu"; id: string }
  /** Session choisie dans le panneau de la barre de menus, avec ce qui y était en cours. */
  | {
      type: "open";
      server: string;
      session: string;
      draft?: string | null;
      mode?: "chat" | "terminal" | null;
    }
  /** Le panneau s'ouvre ou se ferme. Dit au panneau seul. */
  | { type: "panel"; shown: boolean };

export type TerminalNotice =
  | { type: "live" }
  | { type: "reconnecting" }
  | { type: "size"; cols: number; rows: number }
  | { type: "ended"; interrupted: boolean }
  | { type: "failed"; failure: { code: string; detail?: string } };

export interface TerminalSink {
  output: (data: Uint8Array) => void;
  /** L'écran repart de zéro avec ce contenu. */
  snapshot: (data: Uint8Array) => void;
  notice: (notice: TerminalNotice) => void;
}

export interface TerminalHandle {
  input: (data: Uint8Array) => void;
  resize: (cols: number, rows: number) => void;
  theme: (foreground: string, background: string) => void;
  /** Octets dessinés, pour que l'agent n'envoie pas plus vite que l'écran. */
  drawn: (bytes: number) => void;
  close: () => void;
}

export interface AppUpdate {
  version: string;
  notes: string | undefined;
}

export interface Transport {
  call: <T>(name: string, args?: object) => Promise<T>;
  onEvent: (listener: (event: CoreEvent) => void) => () => void;
  openTerminal: (
    args: { server: string; session: string; cols: number; rows: number },
    sink: TerminalSink,
  ) => Promise<TerminalHandle>;
  openUrl: (url: string) => Promise<void>;
  pickFile: (title: string) => Promise<string | null>;
  /** Cherche une nouvelle version de l'app. `null` : à jour, ou mises à jour non configurées. */
  checkUpdate: () => Promise<AppUpdate | null>;
  /** Remplace l'app. Sans `relaunch`, la nouvelle version attend le prochain lancement. */
  installUpdate: (progress: (fraction: number | null) => void, relaunch: boolean) => Promise<void>;
  relaunch: () => Promise<void>;
  /** Commande propre à la coque, pour le panneau de la barre de menus. */
  shell?: (command: "panel_hide" | "panel_open", args?: object) => Promise<void>;
}

const OUTPUT = 1;
const SNAPSHOT = 2;

/** Répartit un message de terminal : un octet de type, puis son contenu. */
export function deliver(message: Uint8Array, sink: TerminalSink): void {
  const body = message.subarray(1);
  if (message[0] === OUTPUT) sink.output(body);
  else if (message[0] === SNAPSHOT) sink.snapshot(body);
  else sink.notice(JSON.parse(new TextDecoder().decode(body)) as TerminalNotice);
}

let current: Promise<Transport> | undefined;

export function transport(): Promise<Transport> {
  current ??= __BRIDGE__
    ? import("./bridge").then((module) =>
        module.bridge(__BRIDGE__ === "self" ? location.host : __BRIDGE__),
      )
    : import("./tauri").then((module) => module.tauri());
  return current;
}

/** Remplace la liaison avec le cœur, dans les tests. */
export function setTransport(replacement: Transport): void {
  current = Promise.resolve(replacement);
}

export async function call<T>(name: string, args: object = {}): Promise<T> {
  return (await transport()).call<T>(name, args);
}
