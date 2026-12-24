import { useState } from "react";
import { drafted, prepare } from "@/features/chat/Composer";
import { KindIcon } from "@/features/tools/icons";
import { limitOf } from "@/features/usage/advice";
import { QuotaBars } from "@/features/usage/Quota";
import { accountOf, nameOf, useQuotas, why } from "@/features/usage/quotas";
import type { Session } from "@/lib/api";
import { when } from "@/lib/format";
import { api, useAction, useLink } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, Dialog, FailureNotice, Notice } from "@/ui";
import { Drop } from "@/ui/Water";
import { labelOf } from "./layout";
import css from "./shell.module.css";

const text = t.shell.switch;

/** Choisir un autre compte du même outil, puis confirmer le passage. Jamais sans ce geste. */
export function SwitchAccount({
  server,
  session,
  account,
  onSwitched,
  onClose,
}: {
  server: string;
  session: Session;
  /** Compte proposé d'emblée, depuis le bandeau. */
  account?: string;
  onSwitched: (session: Session) => void;
  onClose: () => void;
}) {
  const quotas = useQuotas(server, true);
  const offline = useLink(server).state === "offline";
  const [picked, setPicked] = useState(account);
  const current = accountOf(session, quotas.accounts);
  const ranked = quotas.others(session.kind, current?.id);
  const others = (quotas.accounts ?? [])
    .filter((other) => other.tool === session.kind && other.id !== current?.id)
    // Les déconnectés, absents du classement, ferment la liste.
    .sort((a, b) => place(a.id) - place(b.id));
  function place(id: string) {
    const at = ranked.findIndex((advice) => advice.accountId === id);
    return at < 0 ? ranked.length : at;
  }
  const best = ranked[0];
  const advised =
    quotas.advice(session.kind) && best?.reason.kind !== "blocked" ? best?.accountId : undefined;
  const usable = others.filter((other) => other.login !== "logged_out");
  const chosen = usable.find((other) => other.id === picked) ?? usable[0];
  const busy = session.working === true || session.waiting === true;
  const limit = current && limitOf(quotas.reading(current.id), session.limited);
  const agents = (session.agents ?? []).filter((agent) => agent.state === "running").length;

  const change = useAction(async (to: string) => {
    const next = await api<Session>(server, "POST", `/v1/sessions/${session.id}/account`, {
      account_id: to,
    });
    // Proposé, jamais envoyé, et seulement pour reprendre ce que la limite a coupé.
    if (limit && !drafted(next.id)) prepare(next.id, text.draft);
    onSwitched(next);
    onClose();
  });
  const close = () => {
    if (!change.isPending) onClose();
  };
  const move = (step: number) => {
    const at = usable.findIndex((other) => other.id === chosen?.id);
    const next = usable[(at + step + usable.length) % usable.length];
    if (!next) return;
    setPicked(next.id);
    document.getElementById(`account-${next.id}`)?.focus();
  };

  return (
    <Dialog
      open
      onClose={close}
      title={text.entry}
      footer={
        <>
          <Button onClick={close}>{t.common.cancel}</Button>
          <Button
            variant="primary"
            busy={change.isPending}
            disabled={!chosen || busy || offline}
            onClick={() => chosen && change.mutate(chosen.id)}
          >
            {chosen ? text.confirm(nameOf(chosen)) : text.entry}
          </Button>
        </>
      }
    >
      {current && (
        <p>
          {limit
            ? text.limited(
                labelOf(session),
                nameOf(current),
                limit.until === null ? undefined : when(limit.until, quotas.now),
              )
            : text.current(labelOf(session), nameOf(current))}
        </p>
      )}
      <div
        className={css.choices}
        role="radiogroup"
        aria-label={text.accounts}
        onKeyDown={(event) => {
          const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
          if (!step) return;
          event.preventDefault();
          move(step);
        }}
      >
        <Drop selector="[aria-checked=true]" />
        {others.map((other) => {
          const out = other.login === "logged_out";
          return (
            <button
              key={other.id}
              id={`account-${other.id}`}
              type="button"
              role="radio"
              className={css.choice}
              aria-checked={other.id === chosen?.id}
              aria-label={[
                nameOf(other),
                other.id === advised && t.usage.quota.advised,
                out && text.loggedOut,
              ]
                .filter(Boolean)
                .join(", ")}
              aria-describedby={
                out
                  ? undefined
                  : [
                      other.id === advised && `account-${other.id}-reason`,
                      `account-${other.id}-limits`,
                    ]
                      .filter(Boolean)
                      .join(" ")
              }
              tabIndex={other.id === chosen?.id ? 0 : -1}
              autoFocus={other.id === chosen?.id}
              disabled={out}
              onClick={() => setPicked(other.id)}
            >
              <KindIcon of={session} size={18} />
              <span>{nameOf(other)}</span>
              {out ? (
                <small>{text.loggedOut}</small>
              ) : (
                <span id={`account-${other.id}-limits`} className={css.limits}>
                  <QuotaBars
                    account={nameOf(other)}
                    reading={quotas.reading(other.id)}
                    now={quotas.now}
                    full
                  />
                </span>
              )}
              {other.id === advised && best && (
                <small id={`account-${other.id}-reason`} className={css.reason}>
                  {why(best, quotas.now)}
                </small>
              )}
            </button>
          );
        })}
      </div>
      {chosen && <p>{text.body(t.shell.session.kinds[session.kind], nameOf(chosen))}</p>}
      {busy && (
        <Notice tone="warn" title={session.waiting ? text.waiting : text.working}>
          {text.later}
        </Notice>
      )}
      {!busy && agents > 0 && (
        <Notice tone="warn" title={text.agents(agents)}>
          {text.agentsStop(agents)}
        </Notice>
      )}
      {change.error && <FailureNotice failure={change.error} />}
    </Dialog>
  );
}
