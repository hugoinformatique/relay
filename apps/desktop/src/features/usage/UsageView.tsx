import { useEffect, useState } from "react";
import { useProjects } from "@/app/data";
import { Page, Section } from "@/app/Page";
import type { Schemas, Session } from "@/lib/api";
import { count } from "@/lib/format";
import { useApi, useLink } from "@/lib/server";
import { t } from "@/lib/text";
import { Empty, FailureNotice, Notice, Segments, Spinner } from "@/ui";
import { DailyChart } from "./DailyChart";
import { add, lastDays, totalOf, useNow, weight, ZERO, type Tokens } from "./data";
import { AccountLimits, toolName } from "./Limits";
import { ByProject } from "./Projects";
import { Savings, type Ask } from "./Savings";
import { Sessions } from "./Sessions";
import css from "./usage.module.css";

const text = t.usage;

type Period = "7" | "30";

export function UsageView({
  server,
  onOpen,
  onProject,
  onAsk,
}: {
  server: string;
  onOpen: (session: string) => void;
  onAsk: (ask: Ask) => void;
  onProject: (project: string) => void;
}) {
  const [period, setPeriod] = useState<Period>("7");
  const projects = useProjects(server).data ?? [];
  // Toujours 30 jours : passer à 7 est immédiat, même hors ligne.
  const usage = useApi<Schemas["Usage"]>(server, "usage", "/v1/usage?days=30");
  const accounts = useApi<Schemas["Accounts"]>(server, "accounts", "/v1/accounts");
  const sessions = useApi<Session[]>(server, "sessions", "/v1/sessions");
  const offline = useLink(server).state === "offline";
  const now = useNow();
  const data = usage.data;

  // Une première lecture sans rien trouver ne produit aucun événement : on redemande.
  const { refetch, dataUpdatedAt } = usage;
  const indexing = data?.indexing ?? false;
  // La barre latérale garde déjà ces chiffres : à l'ouverture, on les relit.
  useEffect(() => void refetch({ cancelRefetch: false }), [refetch]);
  useEffect(() => {
    if (!indexing || offline) return;
    const timer = setTimeout(() => void refetch(), 3000);
    return () => clearTimeout(timer);
  }, [indexing, offline, refetch, dataUpdatedAt]);

  return (
    <Page title={text.title}>
      {offline && (
        // Le bandeau de la fenêtre annonce la coupure : ici, seulement ce qu'elle change.
        <p className={css.quiet} role="status">
          {data ? text.offlineStale : text.offlineEmpty}
        </p>
      )}
      {usage.error && !offline && <FailureNotice failure={usage.error} />}
      {!data && !usage.error && !offline && (
        <p className={css.loading} role="status">
          <Spinner /> {text.loading}
        </p>
      )}
      {data && (
        <>
          {data.indexing && <Notice title={text.indexing}>{text.indexingBody}</Notice>}
          {data.accounts.length === 0 ? (
            <Empty title={text.noAccounts}>{text.noAccountsBody}</Empty>
          ) : (
            <>
              <Section title={text.limits}>
                <ul className={css.rows}>
                  {data.accounts.map((entry) => (
                    <AccountLimits
                      key={entry.account_id}
                      usage={entry}
                      account={accounts.data?.accounts.find((a) => a.id === entry.account_id)}
                      now={now}
                    />
                  ))}
                </ul>
              </Section>
              <Savings
                server={server}
                usage={data}
                accounts={accounts.data?.accounts}
                days={lastDays(7, data.accounts, now)}
                onAsk={onAsk}
              />
              <Daily
                usage={data}
                accounts={accounts.data?.accounts}
                indexing={data.indexing}
                now={now}
                period={period}
                onPeriod={setPeriod}
              />
              <ByProject
                server={server}
                usage={data}
                days={lastDays(Number(period), data.accounts, now)}
                onOpen={onProject}
              />
              <Section title={text.sessions}>
                <Sessions
                  usage={data.sessions}
                  sessions={sessions.data}
                  projects={projects}
                  onOpen={onOpen}
                />
              </Section>
            </>
          )}
        </>
      )}
    </Page>
  );
}

const COLUMNS = [
  ["input", text.input],
  ["output", text.output],
  ["cache_read", text.cacheRead],
  ["cache_write", text.cacheWrite],
] as const;

function Daily({
  usage,
  accounts,
  indexing,
  now,
  period,
  onPeriod,
}: {
  usage: Schemas["Usage"];
  accounts: Schemas["Account"][] | undefined;
  indexing: boolean;
  now: number;
  period: Period;
  onPeriod: (period: Period) => void;
}) {
  const length = Number(period);
  const dates = lastDays(length, usage.accounts, now);
  const within = new Set(dates);
  const days = dates.map((date) => {
    const entries = usage.accounts.flatMap((a) => a.daily.filter((d) => d.date === date));
    return {
      date,
      tokens: entries.length ? entries.reduce((sum, e) => add(sum, e.tokens), ZERO) : null,
    };
  });
  const rows = usage.accounts.map((entry) => ({
    id: entry.account_id,
    label: accounts?.find((a) => a.id === entry.account_id)?.label ?? toolName(entry.tool),
    tokens: totalOf(entry, within),
  }));
  const known = rows.flatMap((row) => (row.tokens ? [row.tokens] : []));
  const total = known.length ? known.reduce(add, ZERO) : null;
  const cells = (tokens: Tokens | null) =>
    tokens ? (
      <>
        {COLUMNS.map(([key]) => (
          <td key={key}>{count(tokens[key])}</td>
        ))}
        <td>{count(weight(tokens))}</td>
      </>
    ) : (
      <td colSpan={COLUMNS.length + 1}>{text.noData}</td>
    );

  return (
    <Section
      title={text.daily}
      actions={
        <Segments
          label={text.period}
          value={period}
          onChange={onPeriod}
          options={[
            { value: "7", label: text.days(7) },
            { value: "30", label: text.days(30) },
          ]}
        />
      }
    >
      {total ? (
        <>
          <p className={css.total}>{text.total(count(weight(total)), length)}</p>
          <DailyChart days={days} />
          <div className={css.scroll}>
            <table className={css.table}>
              <caption className="visually-hidden">{text.breakdown}</caption>
              <thead>
                <tr>
                  <th scope="col">{text.account}</th>
                  {COLUMNS.map(([key, label]) => (
                    <th key={key} scope="col">
                      {label}
                    </th>
                  ))}
                  <th scope="col">{text.sum}</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((row) => (
                  <tr key={row.id}>
                    <th scope="row">{row.label}</th>
                    {cells(row.tokens)}
                  </tr>
                ))}
              </tbody>
              {rows.length > 1 && (
                <tfoot>
                  <tr>
                    <th scope="row">{text.allAccounts}</th>
                    {cells(total)}
                  </tr>
                </tfoot>
              )}
            </table>
          </div>
        </>
      ) : indexing ? (
        <p className={css.quiet}>{text.indexing}</p>
      ) : (
        <Empty title={text.empty(length)}>{text.emptyBody}</Empty>
      )}
    </Section>
  );
}
