import { ArrowUp, ImageSquare, PencilSimple, X } from "@phosphor-icons/react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import type { Schemas, Session } from "@/lib/api";
import { when } from "@/lib/format";
import { api, onChat, useAction, useLink } from "@/lib/server";
import { t } from "@/lib/text";
import type { Failure } from "@/lib/transport";
import { Button, FailureNotice, IconButton } from "@/ui";
import css from "./chat.module.css";

const text = t.chat.queue;

type Queue = Schemas["Queue"];
export type Queued = Schemas["QueuedMessage"];

/** Demandes à la suite d'une session. `queue` manque si l'agent est trop ancien pour les garder. */
export function useQueue(server: string, session: Session) {
  const client = useQueryClient();
  const { id, queued = 0, queue_hold } = session;
  const path = `/v1/sessions/${id}/queue`;
  const key = [server, "queue", id];
  const online = useLink(server).state === "online";
  const { data, refetch } = useQuery<Queue, Failure>({
    queryKey: key,
    queryFn: () => api<Queue>(server, "GET", path),
    enabled: online,
  });
  useEffect(() => {
    if (online) void refetch();
  }, [online, queued, queue_hold, refetch]);
  // Le fil change plusieurs fois par seconde : on ne relit la suite que s'il y en a une.
  const some = queued > 0 || (data?.items.length ?? 0) > 0;
  useEffect(() => {
    if (!some) return;
    return onChat((from, changed) => {
      if (from === server && (!changed || changed === id)) void refetch({ cancelRefetch: false });
    });
  }, [some, server, id, refetch]);

  const change = async (method: string, rest = "", body?: object) => {
    const queue = await api<Queue>(server, method, path + rest, body);
    await client.cancelQueries({ queryKey: key });
    client.setQueryData(key, queue);
  };
  return {
    queue: data,
    add: (message: { text: string; images?: string[]; resume?: boolean }) =>
      change("POST", "", message),
    remove: (item: Queued) => change("DELETE", `/${item.id}`),
    pause: (paused: boolean) => change("PUT", "", { paused }),
  };
}

export type Line = ReturnType<typeof useQueue>;

/** Ce qui attend son tour, juste au-dessus de la saisie. */
export function Waiting({
  line,
  tool,
  onEdit,
  onSend,
}: {
  line: Line;
  tool: string;
  /** Absents quand la session ne peut rien recevoir. */
  onEdit?: (item: Queued) => void;
  onSend?: (item: Queued) => void;
}) {
  const { queue } = line;
  const act = useAction((action: () => Promise<void>) => action());
  if (!queue?.items.length) return null;
  const { hold, resumes_at_ms: at, items } = queue;
  const paused = hold === "paused" || hold === "failed";
  /** Retirée d'abord : partie entre-temps, elle ne doit pas revenir une seconde fois. */
  const take = (item: Queued, then?: (item: Queued) => void) =>
    act.mutate(async () => {
      await line.remove(item);
      then?.(item);
    });
  return (
    <section className={css.queue} aria-label={text.title}>
      <header>
        <p data-tone={hold === "failed" || hold === "limit" ? "warn" : undefined} role="status">
          {hold === "limit"
            ? text.limit(at == null ? undefined : when(at))
            : hold
              ? text.holds[hold]
              : text.next(tool)}
        </p>
        {hold !== "closed" && (
          <Button variant="plain" onClick={() => act.mutate(() => line.pause(!paused))}>
            {paused ? text.resume : text.pause}
          </Button>
        )}
      </header>
      {act.error && <FailureNotice failure={act.error} />}
      <ol>
        {items.map((item) => {
          const label = item.resume
            ? text.resumed
            : item.text || text.images(item.images?.length ?? 0);
          const pictures = item.text ? (item.images?.length ?? 0) : 0;
          return (
            <li key={item.id}>
              <span title={label}>{label}</span>
              {pictures > 0 && (
                <small aria-label={text.images(pictures)}>
                  <ImageSquare size={14} aria-hidden="true" />
                  {pictures}
                </small>
              )}
              <div>
                {onEdit && !item.resume && (
                  <IconButton label={text.edit} side="top" onClick={() => take(item, onEdit)}>
                    <PencilSimple size={15} />
                  </IconButton>
                )}
                {onSend && (
                  <IconButton label={text.sendNow} side="top" onClick={() => take(item, onSend)}>
                    <ArrowUp size={15} />
                  </IconButton>
                )}
                <IconButton label={text.remove} side="top" onClick={() => take(item)}>
                  <X size={15} />
                </IconButton>
              </div>
            </li>
          );
        })}
      </ol>
    </section>
  );
}

/** À la limite du compte, reprendre tout seul quand il revient. */
export function Comeback({ line, until }: { line: Line; until: number | null }) {
  const act = useAction(() => line.add({ text: "Continue", resume: true }));
  if (!line.queue || line.queue.items.length > 0) return null;
  return (
    <section className={css.queue} aria-label={text.title}>
      <header>
        <p data-tone="warn">{text.reached}</p>
        <Button busy={act.isPending} onClick={() => act.mutate(undefined)}>
          {until === null ? text.comeBack : text.comeBackAt(when(until))}
        </Button>
      </header>
      {act.error && <FailureNotice failure={act.error} />}
    </section>
  );
}
