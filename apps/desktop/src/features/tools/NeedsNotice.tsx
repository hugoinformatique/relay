import { useState } from "react";
import type { Need, Needs, Session } from "@/lib/api";
import { api, client, useAction, useApi } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, Command, FailureNotice, Notice } from "@/ui";
import { claimFocus } from "@/ui/focus";
import { TerminalDialog } from "./TerminalDialog";
import css from "./tools.module.css";

const text = t.needs;

/**
 * Ce que seul un administrateur peut ajouter au serveur, avec la commande exacte. Rien ne s'affiche
 * s'il ne manque rien, ni face à un agent trop ancien pour répondre.
 */
export function NeedsNotice({ server, only }: { server: string; only?: Need }) {
  const [session, setSession] = useState<Session>();
  const needs = useApi<Needs>(server, "needs", "/v1/needs", {
    refetchInterval: session ? 2000 : undefined,
  }).data;
  const open = useAction(() => api<Session>(server, "POST", "/v1/needs/terminal"));
  const done = needs?.missing.length === 0;
  const close = () => {
    if (session) {
      void api(server, "DELETE", `/v1/sessions/${session.id}`).catch(() => undefined);
    }
    setSession(undefined);
    for (const topic of ["needs", "health", "tools", "projects"]) {
      void client.invalidateQueries({ queryKey: [server, topic] });
    }
    // Le bouton d'origine disparaît avec l'avertissement.
    if (done) claimFocus(document.querySelector<HTMLElement>("h1[tabindex]") ?? undefined);
  };

  const shown = needs && !done && (!only || needs.missing.includes(only));
  return (
    <>
      {shown && (
        <Notice tone="warn" title={needs.command ? text.title : text.titleByHand}>
          <div className={css.needs}>
            {needs.missing.map((need) => (
              <p key={need}>{text.why[need]}</p>
            ))}
            {needs.command && !needs.can_run && <p>{text.ask}</p>}
            {needs.command && <Command>{needs.command}</Command>}
            {needs.can_run && (
              <div>
                <Button
                  busy={open.isPending}
                  onClick={() => open.mutate(undefined, { onSuccess: setSession })}
                >
                  {text.run}
                </Button>
              </div>
            )}
          </div>
        </Notice>
      )}
      {open.error && <FailureNotice failure={open.error} />}
      {session && (
        <TerminalDialog
          server={server}
          session={session}
          title={done ? text.done : text.terminal}
          help={text.help}
          done={done}
          onClose={close}
        />
      )}
    </>
  );
}
