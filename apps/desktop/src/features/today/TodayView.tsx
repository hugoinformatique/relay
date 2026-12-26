import { CaretLeft, CaretRight } from "@phosphor-icons/react";
import { useState } from "react";
import { useCan } from "@/app/data";
import type { View } from "@/app/layout";
import { Page, Section } from "@/app/Page";
import { useUnready } from "@/app/Unready";
import { deviceZone, hourOf, isoDay, outcomeText, toneOf } from "@/features/routines/rhythm";
import { KindIcon } from "@/features/tools/icons";
import { useAccounts } from "@/features/tools/signIn";
import { useNow, weight } from "@/features/usage/data";
import { toolName } from "@/features/usage/Limits";
import { nameOf } from "@/features/usage/quotas";
import type { Schemas, Session } from "@/lib/api";
import { count } from "@/lib/format";
import { api, useAction, useApi, useLink } from "@/lib/server";
import { t } from "@/lib/text";
import { Empty, FailureNotice, IconButton } from "@/ui";
import { dayTitle, shift } from "./day";
import css from "./today.module.css";

const text = t.today;

type Digest = Schemas["Digest"];
type Conversation = Schemas["DigestConversation"];

/** Ce que les outils ont fait dans la journée : des faits lus dans leurs journaux, rien d'autre. */
export function TodayView({
  server,
  sessions,
  onShow,
  onOpened,
}: {
  server: string;
  sessions: Session[];
  onShow: (view: View) => void;
  /** Une conversation passée vient d'être rouverte. */
  onOpened: (session: Session) => void;
}) {
  const can = useCan(server);
  const today = isoDay(useNow());
  const [chosen, setChosen] = useState<string>();
  const day = chosen ?? today;
  const query = new URLSearchParams({ day, timezone: deviceZone() });
  const digest = useApi<Digest>(
    server,
    // Une session ouverte ou terminée change ce qu'une ligne doit faire.
    "sessions",
    can("digest") ? `/v1/digest?${query}` : null,
    // Rien ne signale un commit : la journée en cours se relit, et à chaque retour sur l’écran.
    { refetchInterval: day === today ? 30_000 : undefined, refetchOnMount: "always" },
  );
  const unready = useUnready(server, "digest", digest, text);
  const offline = useLink(server).state !== "online";
  const open = useAction(async (conversation: Conversation) => {
    onOpened(
      await api<Session>(server, "POST", "/v1/conversations/open", {
        kind: conversation.kind,
        conversation_id: conversation.conversation_id,
        account_id: conversation.account_id ?? null,
      }),
    );
  });
  const choose = (conversation: Conversation) => {
    // La session notée dans le résumé a pu être terminée depuis : la conversation se rouvre alors.
    const alive = sessions.find((session) => session.id === conversation.session_id);
    if (alive) onShow({ kind: "session", id: alive.id });
    else if (!open.isPending && !offline) open.mutate(conversation);
  };

  const data = unready ? undefined : digest.data;
  const nothing =
    data &&
    !data.projects.length &&
    !data.elsewhere.length &&
    !data.routines.length &&
    !data.accounts.length;
  const move = (step: number) => {
    const next = shift(day, step);
    open.reset();
    setChosen(next >= today ? undefined : next);
  };
  return (
    <Page
      title={dayTitle(day)}
      actions={
        <div className={css.days}>
          <IconButton label={text.previous} onClick={() => move(-1)}>
            <CaretLeft size={16} />
          </IconButton>
          <IconButton label={text.next} disabled={day === today} onClick={() => move(1)}>
            <CaretRight size={16} />
          </IconButton>
        </div>
      }
    >
      {unready}
      {!unready && digest.error && <FailureNotice failure={digest.error} />}
      {open.error && <FailureNotice failure={open.error} />}
      {nothing && <Empty title={text.empty}>{text.emptyBody}</Empty>}
      {data?.projects.map((project) => (
        <Section key={project.path} title={project.name}>
          {project.conversations.length > 0 && (
            <Conversations list={project.conversations} onChoose={choose} />
          )}
          {project.commits.length > 0 && (
            <ul className={css.commits} aria-label={text.commits}>
              {project.commits.map((commit) => (
                <li key={commit.hash}>
                  <time>{hourOf(commit.committed_at_ms)}</time>
                  <span>{commit.subject}</span>
                  <code>{commit.short_hash}</code>
                </li>
              ))}
              {project.commits_total > project.commits.length && (
                <li>{text.moreCommits(project.commits_total - project.commits.length)}</li>
              )}
            </ul>
          )}
        </Section>
      ))}
      {data && data.elsewhere.length > 0 && (
        <Section title={text.elsewhere}>
          <Conversations list={data.elsewhere} onChoose={choose} />
        </Section>
      )}
      {data && data.routines.length > 0 && (
        <Section title={text.routines}>
          <ul className={css.list}>
            {data.routines.map(({ routine_id, name, run }) => {
              const line = (
                <>
                  <time>{hourOf(run.at_ms)}</time>
                  <span className={css.body}>
                    <strong>{name}</strong>
                    <span data-tone={toneOf(run)}>{outcomeText(run)}</span>
                  </span>
                </>
              );
              return (
                <li key={`${routine_id} ${run.id}`}>
                  {run.session_id ? (
                    <button
                      type="button"
                      onClick={() => onShow({ kind: "session", id: run.session_id! })}
                    >
                      {line}
                    </button>
                  ) : (
                    <div>{line}</div>
                  )}
                </li>
              );
            })}
          </ul>
        </Section>
      )}
      {data && data.accounts.length > 0 && <Usage server={server} accounts={data.accounts} />}
    </Page>
  );
}

function Conversations({
  list,
  onChoose,
}: {
  list: Conversation[];
  onChoose: (conversation: Conversation) => void;
}) {
  return (
    <ul className={css.list}>
      {list.map((one) => (
        <li key={`${one.kind} ${one.conversation_id}`}>
          <button type="button" onClick={() => onChoose(one)}>
            <KindIcon of={{ kind: one.kind }} />
            <span className={css.body}>
              <span className={css.head}>
                <strong>{one.name ?? text.unnamed}</strong>
                <small data-state={one.state}>{text.states[one.state]}</small>
              </span>
              {one.asked && one.asked !== one.name && (
                <span className={css.said}>
                  <small>{text.asked}</small>
                  <span>{one.asked}</span>
                </span>
              )}
              {one.answered && (
                <span className={css.said}>
                  <small>{text.answered}</small>
                  <span>{one.answered}</span>
                </span>
              )}
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}

/** Consommation de la journée, par compte, comptée comme dans la vue Consommation. */
function Usage({ server, accounts }: { server: string; accounts: Digest["accounts"] }) {
  const known = useAccounts(server).data?.accounts;
  return (
    <Section title={text.usage}>
      <dl className={css.usage}>
        {accounts.map(({ account_id, usage }) => {
          const account = known?.find((one) => one.id === account_id);
          return (
            <div key={account_id}>
              <dt>
                {account ? `${toolName(account.tool)}, ${nameOf(account)}` : text.unknownAccount}
              </dt>
              <dd>{t.usage.dayTotal(count(weight(usage)))}</dd>
            </div>
          );
        })}
      </dl>
    </Section>
  );
}
