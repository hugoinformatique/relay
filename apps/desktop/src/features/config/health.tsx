import { useState } from "react";
import type { Schemas, Session } from "@/lib/api";
import { api, client, useAction, useApi } from "@/lib/server";
import { ago } from "@/lib/format";
import { t } from "@/lib/text";
import { Button, Disclosure, FailureNotice, Spinner } from "@/ui";
import { TerminalDialog } from "../tools/TerminalDialog";
import css from "./config.module.css";
import { toolName, type Context } from "./shared";

const text = t.config;
const PATH = "/v1/config/mcp/health";
type Check = Schemas["McpCheck"];
export type Health = Schemas["McpHealth"];

/** État réel des serveurs MCP. L'agent le redemande aux outils et prévient quand il l'a. */
export function useMcpHealth(server: string) {
  const [login, setLogin] = useState<{ name: string; session: Session }>();
  const check = useApi<Check>(server, "mcp", PATH).data;
  const again = useAction(() =>
    api<Check>(server, "POST", PATH).then((next) =>
      client.setQueryData([server, "mcp", PATH], next),
    ),
  );
  const open = useAction(({ account_id, name }: Health) =>
    api<Session>(server, "POST", "/v1/config/mcp/login", { account_id, name }),
  );
  const close = () => {
    if (!login) return;
    void api(server, "DELETE", `/v1/sessions/${login.session.id}`).catch(() => undefined);
    setLogin(undefined);
    again.mutate(undefined);
  };
  return {
    check,
    /** État d'un serveur des réglages d'un compte. */
    of: (item: Schemas["McpServer"]) =>
      item.scope === "user"
        ? check?.servers.find(
            (other) =>
              other.tool === item.tool &&
              other.account_id === item.account_id &&
              other.name === item.name,
          )
        : undefined,
    again: () => again.mutate(undefined),
    connect: (health: Health) =>
      open.mutate(health, { onSuccess: (session) => setLogin({ name: health.name, session }) }),
    connecting: open.isPending ? open.variables : undefined,
    error: open.error ?? again.error,
    terminal: login && (
      <TerminalDialog
        server={server}
        session={login.session}
        title={text.loginTitle(login.name)}
        help={text.loginHelp}
        done={false}
        onClose={close}
      />
    ),
  };
}

export type McpHealth = ReturnType<typeof useMcpHealth>;

/** Dernière vérification, et de quoi la refaire. Rien face à un agent trop ancien. */
export function HealthLine({ health }: { health: McpHealth }) {
  const { check } = health;
  if (!check) return null;
  return (
    <div className={css.check}>
      <p className={css.quiet} role="status">
        {check.checking ? (
          <>
            <Spinner /> {text.checking}
          </>
        ) : (
          check.checked_at_ms != null && text.checked(ago(check.checked_at_ms))
        )}
      </p>
      {!check.checking && (
        <Button variant="plain" onClick={health.again}>
          {text.check}
        </Button>
      )}
      {health.error && <FailureNotice failure={health.error} />}
      {health.terminal}
    </div>
  );
}

export function State({ health }: { health: Health }) {
  return <span data-state={health.state}>{text.health[health.state]}</span>;
}

/** Bouton de reconnexion, seulement quand l'outil dit qu'elle est nécessaire. */
export function Reconnect({
  of,
  health,
  first,
}: {
  of?: Health;
  health: McpHealth;
  first?: boolean;
}) {
  if (of?.state !== "needs_login") return null;
  return (
    <Button
      busy={health.connecting === of}
      aria-label={first ? text.connectNamed(of.name) : text.reconnectNamed(of.name)}
      onClick={() => health.connect(of)}
    >
      {first ? text.connect : text.reconnect}
    </Button>
  );
}

/** Serveurs absents des fichiers lus par Relay : connecteurs du compte, extensions. */
export function OtherServers({
  known,
  health,
  ctx,
}: {
  known: Schemas["McpServer"][];
  health: McpHealth;
  ctx: Context;
}) {
  const others = (health.check?.servers ?? []).filter(
    (other) =>
      !known.some(
        (server) =>
          server.tool === other.tool &&
          server.account_id === other.account_id &&
          server.name === other.name,
      ),
  );
  // Rien ne distingue un connecteur jamais utilisé d'un accès expiré : ils restent repliés.
  const idle = others.filter((other) => other.state === "needs_login");
  const active = others.filter((other) => other.state !== "needs_login");
  const row = (other: Health) => (
    <li key={`${other.account_id} ${other.name}`} className={css.plain}>
      <span className={css.main}>
        <strong>{other.name.replace(/^claude\.ai |^plugin:[^:]*:/, "")}</strong>
        <span>
          {[toolName(other.tool), ctx.accountName(other.account_id)].filter(Boolean).join(", ")}
        </span>
      </span>
      <span className={css.aside}>
        {other.state === "needs_login" ? (
          <Reconnect of={other} health={health} first />
        ) : (
          <State health={other} />
        )}
      </span>
    </li>
  );
  if (!others.length) return null;
  return (
    <section className={css.others}>
      <h2>{text.others}</h2>
      {active.length > 0 && <ul className={css.list}>{active.map(row)}</ul>}
      {idle.length > 0 && (
        <Disclosure label={text.available(idle.length)}>
          <ul className={css.list}>{idle.map(row)}</ul>
        </Disclosure>
      )}
    </section>
  );
}
