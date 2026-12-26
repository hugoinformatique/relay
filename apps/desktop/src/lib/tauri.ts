import { Channel, invoke } from "@tauri-apps/api/core";
import { deliver, Failure, type CoreEvent, type Transport } from "./transport";

async function run<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw Failure.from(error);
  }
}

/** Liaison de l'app livrée : le cœur Rust vit dans la coque. */
export function tauri(): Transport {
  const listeners = new Set<(event: CoreEvent) => void>();
  const events = new Channel<CoreEvent>((event) => {
    for (const listener of listeners) listener(event);
  });
  void run("subscribe", { events });

  return {
    call: (name, args = {}) => run("call", { name, args }),
    onEvent: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    openTerminal: async (args, sink) => {
      const output = new Channel<ArrayBuffer | number[]>((message) => {
        // Les petits messages arrivent en tableau, les grands en tampon.
        deliver(new Uint8Array(message), sink);
      });
      const handle = await run<number>("terminal_open", { ...args, output });
      const action = (value: object | string) =>
        void run("terminal_action", { handle, action: value });
      return {
        input: (data) => action({ input: Array.from(data) }),
        resize: (cols, rows) => action({ resize: [cols, rows] }),
        theme: (foreground, background) => action({ theme: [foreground, background] }),
        drawn: (bytes) => action({ drawn: bytes }),
        close: () => action("close"),
      };
    },
    openUrl: (url) => run("open_url", { url }),
    pickFile: (title) => run("pick_file", { title }),
    checkUpdate: () => run("update_check"),
    installUpdate: async (progress, relaunch) => {
      const channel = new Channel<number | null>(progress);
      await run("update_install", { progress: channel, relaunch });
    },
    relaunch: () => run("relaunch"),
    shell: (command, args = {}) => run(command, { ...args }),
  };
}
