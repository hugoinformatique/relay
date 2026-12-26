import { useSyncExternalStore } from "react";
import { transport } from "@/lib/transport";

/** Ce que la coque dit du panneau. `since` : quand il est revenu à l'écran, 0 s'il est caché. */
let value = { since: 0, opened: false };
const listeners = new Set<() => void>();

export function setShown(shown: boolean): void {
  if (shown === value.since > 0) return;
  value = { since: shown ? performance.now() : 0, opened: value.opened || shown };
  for (const listener of listeners) listener();
}

export function watchPanel(): void {
  void transport().then((app) =>
    app.onEvent((event) => {
      if (event.type === "panel") setShown(event.shown);
    }),
  );
}

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

export const usePanelShown = () => useSyncExternalStore(subscribe, () => value);
