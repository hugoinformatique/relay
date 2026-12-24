import { CaretRight } from "@phosphor-icons/react";
import type { Schemas } from "@/lib/api";
import { t } from "@/lib/text";
import { Empty } from "@/ui";
import css from "./config.module.css";
import { Reconnect, State, type Health, type McpHealth } from "./health";
import { origin, type Context } from "./shared";

const text = t.config;

export function McpList({
  servers,
  ctx,
  health,
}: {
  servers: Schemas["McpServer"][];
  ctx: Context;
  health: McpHealth;
}) {
  if (!servers.length) return <Empty title={text.noMcp}>{text.noMcpBody}</Empty>;
  return (
    <ul className={css.list}>
      {servers.map((server) => (
        <li
          key={[
            server.tool,
            server.source_path,
            server.project_path,
            server.name,
            server.account_id,
          ].join(" ")}
        >
          <Row server={server} ctx={ctx} health={health.of(server)} />
          <Reconnect of={health.of(server)} health={health} />
        </li>
      ))}
    </ul>
  );
}

function Row({
  server,
  ctx,
  health,
}: {
  server: Schemas["McpServer"];
  ctx: Context;
  health?: Health;
}) {
  const { detail } = text;
  const secrets = [
    [detail.env, server.env_names],
    [detail.headers, server.header_names],
  ] as const;
  return (
    <details className={css.row}>
      <summary>
        <CaretRight className={css.caret} size={11} weight="bold" aria-hidden="true" />
        <span className={css.main}>
          <strong>{server.name}</strong>
          <span>{origin(server, ctx)}</span>
        </span>
        <span className={css.aside}>
          <span>{text.transport[server.transport]}</span>
          {server.enabled === false ? (
            <span data-off>{text.disabled}</span>
          ) : health ? (
            <State health={health} />
          ) : (
            server.enabled && <span>{text.enabled}</span>
          )}
        </span>
      </summary>
      <dl className={css.detail}>
        {server.command && (
          <>
            <dt>{detail.command}</dt>
            <dd className={css.path} data-selectable>
              {server.command}
            </dd>
          </>
        )}
        {server.origin && (
          <>
            <dt>{detail.address}</dt>
            <dd className={css.path} data-selectable>
              {server.origin}
            </dd>
          </>
        )}
        {server.hidden_args > 0 && (
          <>
            <dt>{detail.hidden}</dt>
            <dd>{text.hidden(server.hidden_args)}</dd>
          </>
        )}
        {secrets.map(
          ([label, names]) =>
            names.length > 0 && (
              <div key={label} className={css.pair}>
                <dt>{label}</dt>
                <dd>
                  <span className={css.path} data-selectable>
                    {names.join(", ")}
                  </span>
                  <small>{text.valuesNeverRead}</small>
                </dd>
              </div>
            ),
        )}
        {server.project_path && (
          <>
            <dt>{detail.project}</dt>
            <dd className={css.path} data-selectable>
              {ctx.short(server.project_path)}
            </dd>
          </>
        )}
        <dt>{detail.file}</dt>
        <dd className={css.path} data-selectable>
          {ctx.short(server.source_path)}
        </dd>
      </dl>
    </details>
  );
}
