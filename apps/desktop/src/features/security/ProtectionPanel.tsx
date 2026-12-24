import { Check, Question } from "@phosphor-icons/react";
import { useState, type ReactNode } from "react";
import type { Measure, PublicPort, Security, Server, Session } from "@/lib/api";
import { api, client, useAction } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, CopyButton, Disclosure, FailureNotice, Notice, Spinner } from "@/ui";
import { TerminalDialog } from "../tools/TerminalDialog";
import {
  MEASURES,
  canChoose,
  keptByDefault,
  portId,
  stateOf,
  useProtection,
  type State,
} from "./protection";
import css from "./protection.module.css";

const text = t.security;

/** Ce qu'il reste à faire : rien, un choix de la personne, ou rien que Relay puisse faire. */
export type Left = "nothing" | "choice" | "blocked";

/** Ce qui protège déjà le serveur, et de quoi poser le reste en une fois. */
export function ProtectionPanel({
  server,
  actions,
}: {
  server: Server;
  /** À côté du bouton, ou seul. */
  actions?: (left: Left) => ReactNode;
}) {
  const [session, setSession] = useState<Session>();
  // Passage lancé d'ici : le précédent, encore en mémoire du serveur, ne se confond pas avec lui.
  const [before, setBefore] = useState<string>();
  const [left, setLeft] = useState<ReadonlySet<Measure>>(new Set());
  const [ports, setPorts] = useState<Readonly<Record<string, boolean>>>({});
  const { security, doors, run } = useProtection(server, session !== undefined);
  const open = useAction((request: object) =>
    api<Session>(server.id, "POST", "/v1/security", request),
  );

  const { data } = security;
  if (!data || (doors.isPending && !doors.error)) {
    return (
      <>
        {security.error ? <FailureNotice failure={security.error} /> : <Spinner />}
        {security.error && actions && <div className={css.actions}>{actions("blocked")}</div>}
      </>
    );
  }

  const phase = run && run.token !== before ? run.phase : undefined;
  const states = Object.fromEntries(
    MEASURES.map((measure) => [measure, stateOf(measure, data, doors.data)]),
  ) as Record<Measure, State>;
  const possible = data.obstacle ? [] : MEASURES.filter((measure) => canChoose(states[measure]));
  const chosen = possible.filter((measure) => !left.has(measure));
  const others = data.ports.filter((port) => !port.ssh);
  const kept = (port: PublicPort) => ports[portId(port)] ?? keptByDefault(port);
  const ready = MEASURES.every((measure) => states[measure] === "on");
  const notes = phase ? (run?.notes ?? []) : [];

  const start = () => {
    setBefore(run?.token);
    const keep = others.filter(kept).map(({ port, transport }) => ({ port, transport }));
    open.mutate({ measures: chosen, keep }, { onSuccess: setSession });
  };
  const close = () => {
    if (session) {
      void api(server.id, "DELETE", `/v1/sessions/${session.id}`).catch(() => undefined);
    }
    setSession(undefined);
    for (const topic of ["security", "doors"]) {
      void client.invalidateQueries({ queryKey: [server.id, topic] });
    }
  };

  return (
    <>
      <div className={css.body} data-scroll={actions && ""}>
        {phase && phase !== "done" && !session && (
          <Notice tone="warn" title={text.phases[phase]}>
            {text.after[phase]}
          </Notice>
        )}
        <ul className={css.measures}>
          {MEASURES.map((measure) => (
            <Row
              key={measure}
              measure={measure}
              state={states[measure]}
              by={measure === "ssh" ? undefined : (data[measure].by ?? undefined)}
              chosen={
                possible.includes(measure)
                  ? {
                      checked: !left.has(measure),
                      onChange: (checked) => {
                        const next = new Set(left);
                        if (checked) next.delete(measure);
                        else next.add(measure);
                        setLeft(next);
                      },
                    }
                  : undefined
              }
            />
          ))}
        </ul>
        {doors.error && <FailureNotice failure={doors.error} />}
        {chosen.includes("ssh") && (
          <Notice tone="warn" title={text.key}>
            {text.keyBody}
          </Notice>
        )}
        {chosen.includes("firewall") && others.length > 0 && (
          <fieldset className={css.ports}>
            <legend>{text.ports}</legend>
            <p>{text.portsBody}</p>
            <div>
              {others.map((port) => (
                <label key={portId(port)}>
                  <input
                    type="checkbox"
                    checked={kept(port)}
                    onChange={(event) =>
                      setPorts({ ...ports, [portId(port)]: event.target.checked })
                    }
                  />
                  <code>{port.transport === "udp" ? text.udp(port.port) : port.port}</code>
                  <span>{port.service ?? port.program ?? text.unnamed}</span>
                </label>
              ))}
            </div>
          </fieldset>
        )}
        {chosen.includes("firewall") && data.docker && (
          <Notice tone="warn" title={text.docker}>
            {text.dockerBody}
          </Notice>
        )}
        {data.obstacle && !ready && (
          <Notice title={text.obstacles[data.obstacle].title}>
            {text.obstacles[data.obstacle].body}
          </Notice>
        )}
        {notes.map((note) => text.notes[note] && <p key={note}>{text.notes[note]}</p>)}
        {data.reboot_required && <p className={css.quiet}>{text.reboot}</p>}
        {(chosen.length > 0 || (data.obstacle === "admin" && !ready)) && <Script security={data} />}
      </div>
      {open.error && <FailureNotice failure={open.error} />}
      {(chosen.length > 0 || actions) && (
        <div className={css.actions}>
          {chosen.length > 0 && (
            <Button
              variant="primary"
              size={actions && "large"}
              busy={open.isPending}
              onClick={start}
            >
              {text.submit}
            </Button>
          )}
          {actions?.(ready ? "nothing" : possible.length > 0 ? "choice" : "blocked")}
        </div>
      )}
      {session && (
        <TerminalDialog
          server={server.id}
          session={session}
          title={text.phases[phase ?? "applying"]}
          help={text.help[phase ?? "applying"]}
          done={phase === "done"}
          onClose={close}
        />
      )}
    </>
  );
}

function Row({
  measure,
  state,
  by,
  chosen,
}: {
  measure: Measure;
  state: State;
  by: string | undefined;
  chosen: { checked: boolean; onChange: (checked: boolean) => void } | undefined;
}) {
  const { label, off, on, unknown } = text.measures[measure];
  const said = state === "on" ? on(by) : state === "off" ? off : unknown(by);
  const Mark = state === "on" ? Check : Question;
  const words = (
    <span>
      <strong>{label}</strong>
      <small>{said}</small>
    </span>
  );
  return (
    <li data-state={state}>
      {chosen ? (
        <label>
          <input
            type="checkbox"
            checked={chosen.checked}
            onChange={(event) => chosen.onChange(event.target.checked)}
          />
          {words}
        </label>
      ) : (
        <div>
          {state === "off" ? (
            <span className={css.missing} aria-hidden="true" />
          ) : (
            <Mark size={16} weight="bold" aria-hidden="true" />
          )}
          {words}
        </div>
      )}
    </li>
  );
}

function Script({ security }: { security: Security }) {
  return (
    <Disclosure label={text.script}>
      <div className={css.script}>
        <pre>{security.script}</pre>
        <CopyButton text={security.script} />
      </div>
    </Disclosure>
  );
}
