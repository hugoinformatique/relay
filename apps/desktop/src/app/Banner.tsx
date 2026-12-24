import { useEffect, useState } from "react";
import { failing, near, stateOf, toolOf, useServices } from "@/features/services/services";
import { daysLeft, useAccounts, useSignIn } from "@/features/tools/signIn";
import { limitOf } from "@/features/usage/advice";
import { accountOf, nameOf, useQuotas } from "@/features/usage/quotas";
import type { Account, Service, Session } from "@/lib/api";
import { when } from "@/lib/format";
import { useLink } from "@/lib/server";
import { t } from "@/lib/text";
import { call } from "@/lib/transport";
import { Button } from "@/ui";
import { useSessions } from "./data";
import css from "./shell.module.css";
import type { useAgentUpdate } from "./updates";

const text = t.shell;
/** Une coupure plus courte se répare seule, sans déranger. */
const PATIENCE = 2500;

/** Refait la liaison, y compris quand le Trousseau l'avait refusée. */
async function retry(server: string) {
  await call("connect", { server }).catch(() => undefined);
  await call("poke");
}

/** Compte à reconnecter : bientôt expiré, ou déjà déconnecté alors que des sessions s'en servent. */
function useEnding(server: string) {
  const accounts = useAccounts(server, 30 * 60_000).data?.accounts;
  const sessions = useSessions(server).data;
  const used = (account: Account) =>
    sessions?.some(
      ({ kind, account_id }) =>
        kind === account.tool && (account_id ? account_id === account.id : account.default),
    );
  return accounts?.find(
    (account) =>
      daysLeft(account) !== undefined || (account.login === "logged_out" && used(account)),
  );
}

/** Session à l'écran arrêtée par sa limite, et le compte avec qui la continuer. */
function useStopped(server: string, session: Session | undefined) {
  const quotas = useQuotas(server);
  const current = session && accountOf(session, quotas.accounts);
  const limit = current && limitOf(quotas.reading(current.id), session.limited);
  if (!session || !current || !limit) return;
  const next = quotas
    .others(session.kind, current.id)
    .find((advice) => advice.reason.kind !== "blocked");
  const account = quotas.accounts?.find((other) => other.id === next?.accountId);
  const until = limit.until === null ? undefined : when(limit.until, quotas.now);
  return account && { session, account, reached: text.switch.reached(nameOf(current), until) };
}

/** Au plus un bandeau : la liaison, la limite atteinte, les comptes et enfin l'agent. */
/** Panne annoncée chez le fournisseur de l'outil affiché. */
function useOutage(server: string, session: Session | undefined) {
  const services = useServices(server).data;
  const tool = session && toolOf(session);
  return services?.find((service) => service.id === tool && failing(service));
}

export function Banner({
  session,
  onSwitch,
  onServices,
  ...props
}: {
  server: string;
  agent: ReturnType<typeof useAgentUpdate>;
  /** Session affichée, s'il y en a une. */
  session?: Session;
  onSwitch: (session: Session, account: string) => void;
  onServices: () => void;
}) {
  const signIn = useSignIn(props.server);
  const ending = useEnding(props.server);
  const stopped = useStopped(props.server, session);
  const outage = useOutage(props.server, session);
  return (
    <>
      <Message
        {...props}
        stopped={stopped}
        onSwitch={onSwitch}
        outage={outage}
        onServices={onServices}
        ending={ending}
        signIn={signIn}
      />
      {signIn.terminal}
    </>
  );
}

function Message({
  server,
  agent,
  stopped,
  onSwitch,
  outage,
  onServices,
  ending,
  signIn,
}: {
  stopped: ReturnType<typeof useStopped>;
  onSwitch: (session: Session, account: string) => void;
  outage?: Service;
  onServices: () => void;
  server: string;
  agent: ReturnType<typeof useAgentUpdate>;
  ending?: Account;
  signIn?: ReturnType<typeof useSignIn>;
}) {
  const status = useLink(server);
  const [hidden, setHidden] = useState<string[]>([]);
  const hide = (message: string) => setHidden((known) => [...known, message]);
  const offline = status.state === "offline";
  const [settled, setSettled] = useState(false);
  useEffect(() => {
    if (!offline) return;
    const timer = setTimeout(() => setSettled(true), PATIENCE);
    return () => {
      clearTimeout(timer);
      setSettled(false);
    };
  }, [offline]);

  // L'agent se relance pendant sa mise à jour : ce n'est pas une panne.
  if (offline && settled && !agent.update.isPending) {
    const reason = status.retrying ? null : t.failure(status.failure.code);
    return (
      <div className={css.banner} data-tone="warn" role="status">
        <p>
          <strong>{reason?.what ?? text.link.offlineTitle}</strong>{" "}
          <span>{reason?.fix ?? text.link.offlineBody}</span>
        </p>
        <Button onClick={() => void retry(server)}>{text.link.retry}</Button>
      </div>
    );
  }

  if (stopped && !hidden.includes(`limit ${stopped.session.id}`)) {
    const { session, account, reached } = stopped;
    return (
      <div className={css.banner} data-tone="warn" role="status">
        <p>
          <strong>{reached}</strong>
        </p>
        <Button variant="plain" onClick={() => hide(`limit ${session.id}`)}>
          {t.common.later}
        </Button>
        <Button variant="primary" onClick={() => onSwitch(session, account.id)}>
          {text.switch.confirm(nameOf(account))}
        </Button>
      </div>
    );
  }

  // Un nouvel incident se montre, même après avoir écarté le précédent.
  const trouble = outage && `service ${outage.id} ${near(outage)[0]?.name ?? outage.level}`;
  if (outage && trouble && !hidden.includes(trouble)) {
    return (
      <div className={css.banner} data-tone="warn" role="status">
        <p>
          <strong>{t.services.banner(outage.vendor, outage.name, stateOf(outage))}</strong>{" "}
          <span>{t.services.bannerBody}</span>
        </p>
        <Button variant="plain" onClick={() => hide(trouble)}>
          {t.common.later}
        </Button>
        <Button onClick={onServices}>{t.services.details}</Button>
      </div>
    );
  }

  const expiry = ending && `${ending.id} ${ending.login_expires_at_ms ?? ending.login}`;
  if (ending && signIn && expiry && !hidden.includes(expiry)) {
    const days = daysLeft(ending);
    const failure = signIn.error && t.failure(signIn.error.code);
    return (
      <div className={css.banner} data-tone="warn" role="status">
        <p>
          <strong>
            {failure
              ? failure.what
              : days === undefined
                ? text.account.out(ending.label)
                : text.account.ending(ending.label, days)}
          </strong>{" "}
          <span>{failure ? failure.fix : text.account.body}</span>
        </p>
        <Button variant="plain" onClick={() => hide(expiry)}>
          {t.common.later}
        </Button>
        <Button variant="primary" busy={signIn.pending} onClick={() => signIn.start(ending)}>
          {text.account.signIn}
        </Button>
      </div>
    );
  }

  if (agent.version.data?.update_available && !hidden.includes("agent")) {
    const { isPending, error, data } = agent.update;
    // L'agent a refusé la nouvelle version et remis l'ancienne : rien n'est cassé, mais il faut le dire.
    const undone = data?.phase === "rolled_back" || data?.phase === "failed";
    const failure = error
      ? t.failure(error.code)
      : undone && !isPending
        ? { what: text.settings.agentRolledBack, fix: text.update.safe }
        : null;
    return (
      <div className={css.banner} data-tone={failure ? "warn" : undefined} role="status">
        <p>
          <strong>{failure ? failure.what : text.update.agent}</strong>{" "}
          <span>
            {failure ? failure.fix : isPending ? text.update.updatingAgent : text.update.safe}
          </span>
        </p>
        {!isPending && (
          <Button variant="plain" onClick={() => hide("agent")}>
            {t.common.later}
          </Button>
        )}
        <Button variant="primary" busy={isPending} onClick={() => agent.update.mutate()}>
          {failure ? t.common.retry : text.settings.updateAgent}
        </Button>
      </div>
    );
  }
  return null;
}
