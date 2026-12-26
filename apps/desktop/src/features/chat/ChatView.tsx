import { ArrowDown, ArrowLeft, Robot } from "@phosphor-icons/react";
import {
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";
import { useCan } from "@/app/data";
import { anchors, keepsPoints, usePoints } from "@/features/points/points";
import { PointsDialog } from "@/features/points/PointsDialog";
import { limitOf } from "@/features/usage/advice";
import { accountOf, useQuotas } from "@/features/usage/quotas";
import type { Chat, ChatAgent, Session } from "@/lib/api";
import { t } from "@/lib/text";
import { Button, Empty, FailureNotice, IconButton, Notice, Popover, Spinner } from "@/ui";
import { isStill } from "@/ui/liquid";
import { Pulse, Stream } from "@/ui/Water";
import css from "./chat.module.css";
import { Composer } from "./Composer";
import { useAgentThread, useConversation } from "./data";
import { pictures, useTray } from "./images";
import { useQueue, Waiting } from "./Queue";
import { Request } from "./Request";
import { Thread } from "./Thread";
import { Weight } from "./Weight";
import { Lane, nameOfAgent, useAgentFacts } from "./Work";

const text = t.chat;
const PATIENCE = 7000;

/** Garde le bas de la conversation en vue, sauf si l'on remonte la lire. */
function useBottom(key: string, first: string | undefined) {
  const scroller = useRef<HTMLDivElement>(null);
  const stuck = useRef(true);
  const [away, setAway] = useState(false);
  useLayoutEffect(() => {
    const element = scroller.current;
    const content = element?.firstElementChild;
    if (!element || !content) return;
    stuck.current = true;
    element.scrollTop = element.scrollHeight;
    let last = element.scrollTop;
    const scrolled = () => {
      const left = element.scrollHeight - element.scrollTop - element.clientHeight;
      // Le contenu qui grandit éloigne le bas sans qu'on ait bougé : seul un geste vers le haut décolle.
      if (left < 48) stuck.current = true;
      else if (element.scrollTop < last - 2) stuck.current = false;
      last = element.scrollTop;
      setAway(!stuck.current && left > 160);
    };
    const observer = new ResizeObserver(() => {
      if (stuck.current) element.scrollTop = element.scrollHeight;
    });
    // Avec sa marge : c'est elle qui grandit quand la base s'agrandit.
    observer.observe(content, { box: "border-box" });
    observer.observe(element);
    element.addEventListener("scroll", scrolled, { passive: true });
    return () => {
      observer.disconnect();
      element.removeEventListener("scroll", scrolled);
    };
  }, [key]);
  const toBottom = (smooth = false) => {
    stuck.current = true;
    setAway(false);
    scroller.current?.scrollTo({
      top: scroller.current.scrollHeight,
      behavior: smooth && !isStill() ? "smooth" : "instant",
    });
  };
  // Les messages plus anciens s'ajoutent en haut sans déplacer ce qu'on lit.
  const held = useRef<number>(undefined);
  useLayoutEffect(() => {
    const element = scroller.current;
    if (element && held.current !== undefined) {
      element.scrollTop = element.scrollHeight - held.current;
    }
    held.current = undefined;
  }, [first]);
  const hold = () => {
    const element = scroller.current;
    if (element) held.current = element.scrollHeight - element.scrollTop;
  };
  return { scroller, away, toBottom, hold };
}

/** La base de verre grandit et se rétracte avec ce qu'elle contient. */
function useSwell(
  box: RefObject<HTMLDivElement | null>,
  frame: RefObject<HTMLDivElement | null>,
  asked: string | undefined,
) {
  // Seule une demande qui arrive ou s'en va la fait onduler : ce qu'on tape la suit sans délai.
  const before = useRef(asked);
  const height = useRef(0);
  useLayoutEffect(() => {
    const outer = box.current;
    const next = outer?.firstElementChild?.getBoundingClientRect().height;
    if (!outer || !next || before.current === asked) return;
    before.current = asked;
    if (isStill()) return;
    outer.animate(
      { height: [`${height.current}px`, `${next}px`] },
      { duration: 280, easing: "cubic-bezier(0.32, 0.72, 0, 1)" },
    );
  }, [box, asked]);
  useLayoutEffect(() => {
    const outer = box.current;
    const inner = outer?.firstElementChild;
    if (!outer || !inner) return;
    const observer = new ResizeObserver(() => {
      height.current = inner.getBoundingClientRect().height;
      frame.current?.style.setProperty("--dock", `${height.current}px`);
    });
    observer.observe(inner);
    return () => observer.disconnect();
  }, [box, frame]);
}

export function ChatView({
  server,
  session,
  active,
  agent,
  onAgent,
  onTerminal,
  onReopen,
  onSettings,
  onReady,
  since,
  stopKey,
}: {
  server: string;
  session: Session;
  active: boolean;
  agent: string | undefined;
  onAgent: (agent: string | undefined) => void;
  onTerminal: () => void;
  onReopen: () => void;
  onSettings: () => void;
  onReady?: () => void;
  /** Passés à la demande et à la saisie, pour le panneau de la barre de menus. */
  since?: number;
  stopKey?: boolean;
}) {
  const { chat, failure, outgoing, reader } = useConversation(server, session.id);
  const tool = t.shell.session.kinds[session.kind];
  const { tray } = useTray(server, session.id);
  const line = useQueue(server, session);
  const quotas = useQuotas(server);
  const account = accountOf(session, quotas.accounts);
  const limit = session.limited
    ? ((account && limitOf(quotas.reading(account.id), true)) ?? { until: null })
    : undefined;
  const [dropping, setDropping] = useState(false);
  const frame = useRef<HTMLDivElement>(null);
  const dock = useRef<HTMLDivElement>(null);
  const { scroller, away, toBottom, hold } = useBottom(agent ?? "", chat?.items[0]?.id);
  useSwell(dock, frame, chat?.requests[0]?.id);

  const asked = chat?.items.findLast(({ content }) => content.type === "user")?.id;
  const kept = usePoints(
    server,
    session.id,
    useCan(server)("sessions.points") && keepsPoints(session),
    asked,
  ).data;
  const back = useMemo(
    () => (kept?.access === "ready" ? anchors(kept.items, chat?.items ?? []) : undefined),
    [kept, chat?.items],
  );
  const [going, setGoing] = useState<string>();

  const settled =
    failure !== undefined ||
    (chat !== undefined && (chat.state !== "starting" || chat.requests.length > 0));
  const [late, setLate] = useState(false);
  useEffect(() => {
    if (settled) {
      onReady?.();
      return;
    }
    const timer = setTimeout(() => setLate(true), PATIENCE);
    return () => clearTimeout(timer);
  }, [settled, onReady]);
  useEffect(() => {
    if (late) onReady?.();
  }, [late, onReady]);

  const [fetching, setFetching] = useState(false);
  const earlier = () => {
    if (fetching) return;
    hold();
    setFetching(true);
    void reader
      .earlier()
      .catch(() => undefined)
      .finally(() => setFetching(false));
  };

  const terminal = <Button onClick={onTerminal}>{text.status.openTerminal}</Button>;
  const request = chat?.requests[0];
  const agents = chat?.agents ?? [];
  const busy = chat?.busy ?? false;
  const working = agents.filter((item) => item.state === "running").length;
  const reading = agents.find((item) => item.id === agent);
  const empty = chat?.state === "ready" && chat.items.length === 0 && outgoing.length === 0;

  const bottom = (): ReactNode => {
    if (failure && !chat) {
      return failure.code === "not_found" ? (
        <Notice
          title={text.status.agentTooOldTitle}
          action={<Button onClick={onSettings}>{t.shell.settings.title}</Button>}
        >
          {text.status.agentTooOldBody}
        </Notice>
      ) : (
        <FailureNotice failure={failure} action={terminal} />
      );
    }
    if (chat?.state === "interrupted" || session.state === "interrupted") {
      return (
        <>
          <Waiting line={line} tool={tool} />
          <Notice
            tone="warn"
            title={text.status.interruptedTitle}
            action={
              <Button variant="primary" onClick={onReopen}>
                {t.shell.session.reopen}
              </Button>
            }
          >
            {text.status.interruptedBody}
          </Notice>
        </>
      );
    }
    if (chat?.state === "closed") {
      return (
        <>
          <Waiting line={line} tool={tool} />
          <Notice
            title={text.status.closedTitle(tool)}
            action={
              <>
                {terminal}
                <Button variant="primary" onClick={onReopen}>
                  {t.shell.session.reopen}
                </Button>
              </>
            }
          >
            {text.status.closedBody}
          </Notice>
        </>
      );
    }
    if (chat?.state === "tool_too_old") {
      return (
        <Notice
          tone="warn"
          title={text.status.tooOldTitle(tool)}
          action={<Button onClick={onSettings}>{t.shell.settings.title}</Button>}
        >
          {text.status.tooOldBody}
        </Notice>
      );
    }
    if (request) {
      return (
        <Request
          key={request.id}
          request={request}
          tool={tool}
          agents={agents}
          position={
            chat.requests.length > 1 ? text.request.position(1, chat.requests.length) : undefined
          }
          onReply={(reply) => reader.reply(request.id, reply)}
          since={since}
        />
      );
    }
    return (
      <>
        {chat?.state === "read_only" && (
          <Notice title={text.status.readOnlyTitle} action={terminal}>
            {text.status.readOnlyBody}
          </Notice>
        )}
        {late && !settled && (
          <Notice title={text.status.startingTitle(tool)} action={terminal}>
            {text.status.startingBody}
          </Notice>
        )}
        <Composer
          server={server}
          session={session.id}
          folders={[session.project_path, session.cwd].filter((path): path is string => !!path)}
          tool={tool}
          active={active}
          busy={busy}
          line={line}
          limit={limit}
          onSend={async ({ text: message, images, later }) => {
            if (later) {
              await line.add({ text: message, images: images.flatMap(({ id }) => id ?? []) });
              return;
            }
            toBottom();
            await reader.send(message, images);
          }}
          onInterrupt={reader.interrupt}
          onTerminal={onTerminal}
          stopKey={stopKey}
        />
      </>
    );
  };

  return (
    <div
      ref={frame}
      className={css.frame}
      data-drop={dropping || undefined}
      onDragOver={(event) => {
        if (!event.dataTransfer.types.includes("Files")) return;
        event.preventDefault();
        event.dataTransfer.dropEffect = "copy";
        setDropping(true);
      }}
      onDragLeave={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setDropping(false);
      }}
      onDrop={(event) => {
        event.preventDefault();
        setDropping(false);
        void tray.add(pictures(event.dataTransfer));
      }}
    >
      <div ref={scroller} className={css.scroller} tabIndex={-1}>
        <div className={css.column} role="log" aria-label={text.thread} aria-live="off">
          {agent ? (
            <AgentThread
              server={server}
              session={session.id}
              agent={agent}
              about={reading}
              onAgent={onAgent}
            />
          ) : (
            <>
              {chat?.has_earlier && (
                <Button variant="plain" className={css.earlier} busy={fetching} onClick={earlier}>
                  {text.earlier}
                </Button>
              )}
              {!chat && !failure && (
                <div className={css.working} role="status">
                  <Spinner />
                  {text.loading}
                </div>
              )}
              {empty && <Empty title={text.emptyTitle(tool)}>{text.emptyBody}</Empty>}
              {chat && (
                <Thread
                  chat={chat}
                  tool={tool}
                  outgoing={outgoing}
                  onAgent={onAgent}
                  back={back}
                  onBack={setGoing}
                />
              )}
            </>
          )}
        </div>
      </div>
      {going && (
        <PointsDialog
          server={server}
          session={session}
          point={going}
          onClose={() => setGoing(undefined)}
        />
      )}
      <div className={css.dock}>
        <div className={css.above}>
          {agents.length > 0 && (
            <Popover
              trigger={
                <Button className={`glass ${css.pill}`} data-held={working > 0 || undefined}>
                  {working > 0 ? <Pulse size={16} /> : <Robot size={15} aria-hidden="true" />}
                  {working > 0 ? text.agents.active(working) : text.agents.count(agents.length)}
                </Button>
              }
              label={text.agents.title}
            >
              {(close) => (
                <ul className={css.lanes}>
                  <Stream />
                  {agents.map((item) => (
                    <Lane
                      key={item.id}
                      agent={item}
                      narrow
                      onOpen={(id) => {
                        onAgent(id);
                        close();
                      }}
                    />
                  ))}
                </ul>
              )}
            </Popover>
          )}
          {!agent && chat?.state === "ready" && !empty && (
            <Weight
              server={server}
              session={session.id}
              busy={busy || request !== undefined}
              onSend={(command) => reader.send(command)}
            />
          )}
          {away && (
            <IconButton
              label={text.newMessages}
              side="top"
              className={`glass ${css.down}`}
              onClick={() => toBottom(true)}
            >
              <ArrowDown size={15} />
            </IconButton>
          )}
        </div>
        {working > 0 && (
          <svg className={css.neck} viewBox="0 0 48 8" aria-hidden="true">
            <path d="M0 0H48C34 .6 33 7.4 48 8H0C15 7.4 14 .6 0 0Z" />
          </svg>
        )}
        <div ref={dock} className={`glass ${css.base}`} data-pool>
          <div>
            {agent ? <AgentBar agent={reading} onBack={() => onAgent(undefined)} /> : bottom()}
          </div>
        </div>
      </div>
    </div>
  );
}

/** À la place de la saisie : on ne parle pas à un sous-agent, on revient à qui l'a lancé. */
function AgentBar({ agent, onBack }: { agent: ChatAgent | undefined; onBack: () => void }) {
  const facts = useAgentFacts(agent);
  return (
    <div className={css.return}>
      <Button variant="plain" autoFocus onClick={onBack}>
        <ArrowLeft size={15} aria-hidden="true" />
        {text.agents.back}
      </Button>
      <span className={css.aside}>{facts}</span>
    </div>
  );
}

function AgentThread({
  server,
  session,
  agent,
  about,
  onAgent,
}: {
  server: string;
  session: string;
  agent: string;
  about: ChatAgent | undefined;
  onAgent: (id: string) => void;
}) {
  const { data, error } = useAgentThread(server, session, agent);
  const chat: Chat | undefined = data;
  const name = nameOfAgent(about);
  const made = [about?.title && about.kind, about?.model].filter(Boolean).join(" · ");
  return (
    <section className={css.inside} aria-label={text.agentThread(name)}>
      <header>
        {about?.state === "running" ? <Pulse size={22} /> : <Robot size={18} aria-hidden="true" />}
        <h2>{name}</h2>
        {made && <span className={css.aside}>{made}</span>}
      </header>
      {error && <FailureNotice failure={error} />}
      {chat?.items.length === 0 && <p className={css.faint}>{text.agents.empty}</p>}
      {chat && <Thread chat={chat} tool={text.agents.self} onAgent={onAgent} />}
    </section>
  );
}
