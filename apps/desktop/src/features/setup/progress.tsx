import { Check, X } from "@phosphor-icons/react";
import { useEffect, useState, type ReactNode } from "react";
import type { Progress } from "@/lib/api";
import { transport } from "@/lib/transport";
import { Spinner } from "@/ui";
import css from "./setup.module.css";

/** Avancement annoncé par le cœur pour une configuration en cours. */
export function useProgress(server: string): [Progress, () => void] {
  const [progress, setProgress] = useState<Progress>({});
  useEffect(() => {
    let stop: (() => void) | undefined;
    let left = false;
    void transport().then((app) => {
      if (left) return;
      stop = app.onEvent((event) => {
        if (event.type === "setup" && event.server === server) {
          setProgress((current) => ({ ...current, [event.step]: event.state }));
        }
      });
    });
    return () => {
      left = true;
      stop?.();
    };
  }, [server]);
  return [progress, () => setProgress({})];
}

export type CheckState = "next" | "running" | "done" | "failed";

export function Checks({
  items,
}: {
  items: { id: string; label: string; state: CheckState; note?: ReactNode }[];
}) {
  return (
    <ol className={css.checks} aria-live="polite">
      {items.map((item) => (
        <li key={item.id} className={css.check} data-state={item.state}>
          {item.state === "done" ? (
            <Check size={16} weight="bold" aria-hidden="true" />
          ) : item.state === "failed" ? (
            <X size={16} weight="bold" aria-hidden="true" />
          ) : item.state === "running" ? (
            <Spinner />
          ) : (
            <span className={css.pendingMark} />
          )}
          <span>{item.label}</span>
          {item.note && <small>{item.note}</small>}
        </li>
      ))}
    </ol>
  );
}

/** Déduit l'état de chaque étape : la première qui n'est pas faite est en cours, ou en échec. */
export function states<Id extends string>(
  ids: readonly Id[],
  progress: Progress,
  running: boolean,
  failed: boolean,
): Record<Id, CheckState> {
  let open = true;
  const result = {} as Record<Id, CheckState>;
  for (const id of ids) {
    if (progress[id] === "done") result[id] = "done";
    else {
      result[id] = open && running ? "running" : open && failed ? "failed" : "next";
      open = false;
    }
  }
  return result;
}
