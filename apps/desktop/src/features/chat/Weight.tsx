import { useState } from "react";
import { useNow } from "@/features/usage/data";
import type { Schemas } from "@/lib/api";
import { count } from "@/lib/format";
import { useApi } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, Popover } from "@/ui";
import css from "./chat.module.css";

const text = t.chat.weight;

/** En dessous, une conversation se poursuit sans qu'il y ait rien à dire. Seuil propre à Relay. */
const HEAVY = 150_000;

/** Prévient qu'une conversation pèse à chaque message, et propose les deux façons d'en sortir. */
export function Weight({
  server,
  session,
  busy,
  onSend,
}: {
  server: string;
  session: string;
  busy: boolean;
  onSend: (command: string) => Promise<unknown>;
}) {
  const usage = useApi<Schemas["Usage"]>(server, "usage", "/v1/usage?days=30").data;
  const now = useNow();
  // Une fois la commande partie, ce poids ne vaut plus : attendre la mesure suivante.
  const [settled, setSettled] = useState<number>();
  const own = usage?.sessions.find((item) => item.session_id === session);
  const tokens = own?.context_tokens;
  if (!tokens || tokens < HEAVY || tokens === settled) return null;
  const cold = own.cache_expires_at_ms != null && own.cache_expires_at_ms < now;
  return (
    <Popover
      label={text.title}
      trigger={<Button className={`glass ${css.pill}`}>{text.pill(count(tokens))}</Button>}
    >
      {(close) => (
        <div className={css.weight}>
          <p>{cold ? text.cold(count(tokens)) : text.warm(count(tokens))}</p>
          {(["clear", "compact"] as const).map((command) => (
            <button
              key={command}
              type="button"
              disabled={busy}
              onClick={() => {
                close();
                void onSend(`/${command}`).then(
                  () => setSettled(tokens),
                  () => undefined,
                );
              }}
            >
              <strong>{text[command].title}</strong>
              <small>{text[command].body}</small>
            </button>
          ))}
          {busy && <p className={css.faint}>{text.busy}</p>}
        </div>
      )}
    </Popover>
  );
}
