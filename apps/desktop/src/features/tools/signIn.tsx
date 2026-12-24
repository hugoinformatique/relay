import { useState } from "react";
import type { Account, Schemas, Session } from "@/lib/api";
import { api, client, useAction, useApi } from "@/lib/server";
import { t } from "@/lib/text";
import { TerminalDialog } from "./TerminalDialog";

const text = t.tools;
const DAY = 86_400_000;
/** Claude Code prévient lui aussi pendant les trois derniers jours. */
const NOTICE = 3 * DAY;

export const useAccounts = (server: string, refetchInterval?: number) =>
  useApi<Schemas["Accounts"]>(server, "accounts", "/v1/accounts", { refetchInterval });

/** Jours avant la fin annoncée de la connexion ; rien si elle est loin, ou inconnue. */
export function daysLeft(account: Account, now = Date.now()): number | undefined {
  const end = account.login === "logged_in" ? account.login_expires_at_ms : null;
  if (end == null || end <= now || end - now > NOTICE) return undefined;
  return Math.floor((end - now) / DAY);
}

/** Ouvre la connexion d'un compte dans un terminal, le temps qu'elle aboutisse. */
export function useSignIn(server: string) {
  const [current, setCurrent] = useState<{ account: Account; session: Session }>();
  const login = useAction((account: Account) =>
    api<Session>(server, "POST", `/v1/accounts/${account.id}/login`),
  );
  const close = () => {
    if (current) {
      void api(server, "DELETE", `/v1/sessions/${current.session.id}`).catch(() => undefined);
    }
    setCurrent(undefined);
    void client.invalidateQueries({ queryKey: [server, "accounts"] });
  };
  return {
    start: (account: Account) =>
      login.mutate(account, { onSuccess: (session) => setCurrent({ account, session }) }),
    pending: login.isPending,
    error: login.error,
    terminal: current && <LoginTerminal server={server} {...current} onClose={close} />,
  };
}

/** Connexion d'un compte dans un vrai terminal : Relay ne voit ni code ni mot de passe. */
function LoginTerminal({
  server,
  account,
  session,
  onClose,
}: {
  server: string;
  account: Account;
  session: Session;
  onClose: () => void;
}) {
  const accounts = useAccounts(server, 3000).data?.accounts;
  const now = accounts?.find((other) => other.id === account.id);
  // `account` date de l'ouverture : une connexion renouvelée se voit à sa nouvelle échéance.
  const renewed = (now?.login_expires_at_ms ?? 0) > (account.login_expires_at_ms ?? 0);
  const done = now?.login === "logged_in" && (account.login !== "logged_in" || renewed);
  return (
    <TerminalDialog
      server={server}
      session={session}
      title={done ? text.loginDone : text.loginTitle(account.label)}
      help={text.loginHelp}
      done={done}
      onClose={onClose}
    />
  );
}
