import { Hourglass, X } from "@phosphor-icons/react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { useCan } from "@/app/data";
import type { Schemas, Session } from "@/lib/api";
import { when } from "@/lib/format";
import { api, onChat, useAction, useLink } from "@/lib/server";
import { t } from "@/lib/text";
import type { Failure } from "@/lib/transport";
import { FailureNotice, IconButton } from "@/ui";
import css from "./chat.module.css";

const text = t.chat.waits;

type List = Schemas["Waits"];
type Wait = Schemas["Wait"];

/** La phrase en trois morceaux : ce qui précède la cible, la cible, ce qui la suit. */
export function sentence(wait: Wait, now = Date.now()): [string, string, string] {
  const until = text.until(when(wait.until_ms, now));
  // Un agent plus récent peut surveiller ce que cette version ne connaît pas.
  if (!Object.hasOwn(text, wait.event)) return [text.unknown, "", until];
  const [before, after] = text[wait.event];
  return [before, wait.target, after + until];
}

/** Ce que Merja surveille pour une session. Rien n'est demandé à un agent trop ancien. */
export function useWaits(server: string, session: Session) {
  const client = useQueryClient();
  const { id, waits = 0 } = session;
  const path = `/v1/sessions/${id}/waits`;
  const key = [server, "waits", id];
  const known = useCan(server)("sessions.waits");
  const enabled = useLink(server).state === "online" && known;
  const { data, refetch } = useQuery<List, Failure>({
    queryKey: key,
    queryFn: () => api<List>(server, "GET", path),
    enabled,
  });
  useEffect(() => {
    if (enabled) void refetch();
  }, [enabled, waits, refetch]);
  // Comme pour la suite : le fil change souvent, on ne relit que s'il y a quelque chose.
  const some = waits > 0 || (data?.items.length ?? 0) > 0;
  useEffect(() => {
    if (!some || !enabled) return;
    return onChat((from, changed) => {
      if (from === server && (!changed || changed === id)) void refetch({ cancelRefetch: false });
    });
  }, [some, enabled, server, id, refetch]);

  return {
    items: data?.items ?? [],
    cancel: async (wait: Wait) => {
      const left = await api<List>(server, "DELETE", `${path}/${wait.id}`);
      await client.cancelQueries({ queryKey: key });
      client.setQueryData(key, left);
    },
  };
}

export type Watching = ReturnType<typeof useWaits>;

/** Ce que la session attend, au-dessus de ce qui attend son tour. */
export function Waits({ waits }: { waits: Watching }) {
  const act = useAction((wait: Wait) => waits.cancel(wait));
  if (!waits.items.length) return null;
  return (
    <section className={`${css.queue} ${css.waits}`} aria-label={text.title}>
      {act.error && <FailureNotice failure={act.error} />}
      <ul>
        {waits.items.map((wait) => {
          const [before, target, after] = sentence(wait);
          const full = before + target + after;
          return (
            <li key={wait.id}>
              <Hourglass size={14} aria-hidden="true" />
              <span title={wait.note ? `${full}\n${wait.note}` : full}>
                {before}
                {target && <span dir="auto">{target}</span>}
                {after}
              </span>
              <div>
                <IconButton label={text.cancel} side="top" onClick={() => act.mutate(wait)}>
                  <X size={15} />
                </IconButton>
              </div>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
