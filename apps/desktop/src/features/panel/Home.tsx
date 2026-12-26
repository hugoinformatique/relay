import { useEffect, useRef } from "react";
import { Request } from "@/features/chat/Request";
import { useConversation } from "@/features/chat/data";
import { labelOf, chats } from "@/app/layout";
import type { Server } from "@/lib/api";
import { ago } from "@/lib/format";
import { t } from "@/lib/text";
import { Button, Empty, FailureNotice, Notice } from "@/ui";
import { arrange, GROUPS, useSessionsOf, usePulse, type Entry, type Group } from "./data";
import { Loading } from "./Panel";
import css from "./panel.module.css";
import { openRelay } from "./shell";

const text = t.panel;

export function Home({
  servers,
  since,
  onTalk,
  onNew,
}: {
  servers: Server[];
  since: number;
  onTalk: (server: string, session: string) => void;
  onNew: () => void;
}) {
  const { entries, pending, offline } = useSessionsOf(servers);
  const groups = arrange(entries, usePulse().data);
  const many = servers.length > 1;
  const list = useRef<HTMLDivElement>(null);
  const unreachable = offline.length === servers.length;

  // Sur la fenêtre : les flèches servent dès l'ouverture, avant que rien n'ait le focus.
  useEffect(() => {
    const move = (event: KeyboardEvent) => {
      const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
      // Les réponses d'une question ont leurs propres flèches.
      if (!step || event.defaultPrevented) return;
      const rows = [...(list.current?.querySelectorAll<HTMLElement>("[data-row]") ?? [])];
      if (rows.length === 0) return;
      event.preventDefault();
      const at = rows.indexOf(event.target as HTMLElement);
      const next = at < 0 ? (step > 0 ? 0 : rows.length - 1) : at + step;
      rows[(next + rows.length) % rows.length]?.focus();
    };
    window.addEventListener("keydown", move);
    return () => window.removeEventListener("keydown", move);
  }, []);

  return (
    <div ref={list} className={css.scroll}>
      {offline.map((server) => (
        <Notice
          key={server.id}
          tone="warn"
          title={unreachable && !many ? text.offline : text.offlineServer(server.name)}
        >
          {text.offlineBody}
        </Notice>
      ))}
      {entries.length === 0 ? (
        pending ? (
          <Loading />
        ) : (
          !unreachable && (
            <Empty
              title={text.emptyTitle}
              action={
                <Button variant="primary" onClick={onNew}>
                  {text.add}
                </Button>
              }
            >
              {text.emptyBody}
            </Empty>
          )
        )
      ) : (
        GROUPS.filter((group) => groups[group].length > 0).map((group) => (
          <section key={group} aria-labelledby={`group-${group}`}>
            <h2 id={`group-${group}`}>{text.groups[group]}</h2>
            <ul>
              {groups[group].map((entry) => (
                <li key={`${entry.server.id} ${entry.session.id}`}>
                  <Row entry={entry} group={group} many={many} onTalk={onTalk} />
                  {group === "asking" && chats(entry.session.kind) && (
                    <Asked entry={entry} since={since} />
                  )}
                </li>
              ))}
            </ul>
          </section>
        ))
      )}
    </div>
  );
}

function Row({
  entry: { server, session },
  group,
  many,
  onTalk,
}: {
  entry: Entry;
  group: Group;
  many: boolean;
  onTalk: (server: string, session: string) => void;
}) {
  const talks = chats(session.kind);
  const folder = (session.project_path ?? session.cwd).split("/").filter(Boolean).at(-1);
  // Deux sessions du même dossier portent souvent le même nom.
  const last = group === "done" || group === "recent" ? session.last_activity_ms : null;
  const state =
    group === "recent" ? (session.state === "interrupted" ? text.state.interrupted : null) : null;
  return (
    <button
      type="button"
      data-row
      className={css.row}
      onClick={() =>
        talks
          ? onTalk(server.id, session.id)
          : openRelay({ server: server.id, session: session.id })
      }
    >
      <strong>{labelOf(session)}</strong>
      <small>
        {[folder, many && server.name, state, !talks && text.terminal, last != null && ago(last)]
          .filter(Boolean)
          .join(" · ")}
      </small>
    </button>
  );
}

/** La question ou l'autorisation, avec ses réponses : on répond sans entrer dans la conversation. */
function Asked({ entry: { server, session }, since }: { entry: Entry; since: number }) {
  const { chat, failure, reader } = useConversation(server.id, session.id);
  const request = chat?.requests[0];
  if (failure && !chat) return <FailureNotice failure={failure} />;
  if (!request) return null;
  return (
    <Request
      key={request.id}
      request={request}
      tool={t.shell.session.kinds[session.kind]}
      agents={chat.agents}
      position={
        chat.requests.length > 1 ? t.chat.request.position(1, chat.requests.length) : undefined
      }
      onReply={(reply) => reader.reply(request.id, reply)}
      since={since}
    />
  );
}
