// Le verre de la fenêtre a besoin d'un bureau derrière lui : ici, un faux, pour les essais.
import "../styles/desktop.css";
import { deliver, Failure, type CoreEvent, type Transport } from "./transport";

/** Liaison de développement : le même cœur Rust, servi par `examples/bridge.rs`. */
export function bridge(address: string): Transport {
  const listeners = new Set<(event: CoreEvent) => void>();
  // Un état annoncé avant que la page n'écoute serait perdu : les appels attendent la première écoute.
  let heard: () => void;
  const listening = new Promise<void>((resolve) => {
    heard = resolve;
  });
  const listen = () => {
    const socket = new WebSocket(`ws://${address}/events`);
    socket.onmessage = (message: MessageEvent<string>) => {
      const event = JSON.parse(message.data) as CoreEvent;
      for (const listener of listeners) listener(event);
    };
    socket.onopen = () => heard();
    socket.onclose = () => setTimeout(listen, 1000);
  };
  listen();

  return {
    call: async <T>(name: string, args: object = {}) => {
      await listening;
      const response = await fetch(`http://${address}/call/${name}`, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify(args),
      });
      const body: unknown = await response.json();
      if (!response.ok) throw Failure.from(body);
      return body as T;
    },
    onEvent: (listener) => {
      listeners.add(listener);
      // Ici, aucune coque n'ouvre le panneau : sa page se dit montrée d'emblée.
      if (new URLSearchParams(location.search).get("window") === "panel") {
        queueMicrotask(() => listener({ type: "panel", shown: true }));
      }
      return () => listeners.delete(listener);
    },
    openTerminal: ({ server, session, cols, rows }, sink) => {
      const query = new URLSearchParams({ server, session, cols: `${cols}`, rows: `${rows}` });
      const socket = new WebSocket(`ws://${address}/terminal?${query}`);
      socket.binaryType = "arraybuffer";
      socket.onmessage = (message: MessageEvent<ArrayBuffer>) => {
        deliver(new Uint8Array(message.data), sink);
      };
      const send = (data: Uint8Array<ArrayBuffer> | string) => {
        if (socket.readyState === WebSocket.OPEN) socket.send(data);
      };
      const handle = {
        input: (data: Uint8Array) => send(new Uint8Array(data)),
        resize: (columns: number, lines: number) =>
          send(JSON.stringify({ resize: [columns, lines] })),
        theme: (foreground: string, background: string) =>
          send(JSON.stringify({ theme: [foreground, background] })),
        drawn: (bytes: number) => send(JSON.stringify({ drawn: bytes })),
        close: () => socket.close(),
      };
      return new Promise((resolve, reject) => {
        socket.onopen = () => resolve(handle);
        socket.onerror = () => reject(new Failure("offline"));
      });
    },
    openUrl: (url) => {
      window.open(url, "_blank", "noopener");
      return Promise.resolve();
    },
    pickFile: (title) => Promise.resolve(window.prompt(title)),
    checkUpdate: async () => {
      const response = await fetch(`http://${address}/app-update`);
      return (await response.json()) as { version: string; notes: string } | null;
    },
    installUpdate: async (progress, relaunch) => {
      for (let part = 0; part <= 10; part += 1) {
        progress(part / 10);
        await new Promise((resolve) => setTimeout(resolve, 80));
      }
      if (relaunch) throw new Failure("update_failed", "pont de développement");
    },
    relaunch: () => {
      window.location.reload();
      return Promise.resolve();
    },
    // Les parcours lisent ce que la page aurait demandé à la coque.
    shell: (command, args = {}) => {
      window.dispatchEvent(new CustomEvent("relay:shell", { detail: { command, ...args } }));
      return Promise.resolve();
    },
  };
}
