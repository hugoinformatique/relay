import { useState } from "react";
import type { Job, Session } from "@/lib/api";
import { api, useAction, useApi, useJob } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, Dialog } from "@/ui";
import type { Runs } from "./icons";

const text = t.tools;

const runs = (session: Session, of: Runs) =>
  session.state === "running" &&
  session.kind === of.kind &&
  (of.kind !== "assistant" || session.assistant === of.assistant);

/**
 * Installation et mise à jour d'un outil. Des sessions s'en servent : Relay propose de les fermer le
 * temps de l'opération, puis l'agent les rouvre.
 */
export function useTool(server: string, of: Runs, name: string) {
  const path = of.kind === "assistant" ? `/v1/assistants/${of.assistant}` : `/v1/tools/${of.kind}`;
  const [started, setStarted] = useState<string>();
  const [asking, setAsking] = useState(false);
  const job = useJob(server, started);
  const sessions = useApi<Session[]>(server, "sessions", "/v1/sessions").data ?? [];
  const open = sessions.filter((session) => runs(session, of));
  const run = useAction((action: string) =>
    api<Job>(server, "POST", `${path}/${action}`).then((begun) => setStarted(begun.id)),
  );
  const update = () =>
    run.mutate("update", {
      // L'agent en juge : une session dont l'outil est déjà quitté ne gêne pas.
      onError: (failure) => failure.code === "sessions_open" && setAsking(true),
    });
  const blocked = run.error?.code === "sessions_open";
  return {
    job,
    running: run.isPending || job?.state === "running",
    error: blocked ? null : run.error,
    install: (onSuccess?: () => void) => run.mutate("install", { onSuccess }),
    update,
    question: (
      <Dialog
        open={asking}
        onClose={() => setAsking(false)}
        title={text.updateTitle(name)}
        footer={
          <>
            <Button variant="plain" onClick={() => setAsking(false)}>
              {t.common.later}
            </Button>
            <Button
              variant="primary"
              onClick={() => {
                setAsking(false);
                run.mutate("update?close_sessions=true");
              }}
            >
              {text.closeAndUpdate(open.length)}
            </Button>
          </>
        }
      >
        <p>{text.inUse(open.map((session) => session.title ?? session.name))}</p>
        <p>{of.kind === "assistant" ? text.reopensTool : text.reopens(open.length)}</p>
      </Dialog>
    ),
  };
}
