import {
  CalendarBlank,
  ChartBar,
  Clock,
  DotsThree,
  Folder,
  FolderSimplePlus,
  Gear,
  GitPullRequest,
  GraduationCap,
  Heartbeat,
  PlugsConnected,
  Plus,
  SidebarSimple,
} from "@phosphor-icons/react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { PortRows } from "@/features/ports/PortButton";
import { appsOf, type Apps } from "@/features/ports/ports";
import { group, usePulls } from "@/features/pulls/pulls";
import { failing, useServices } from "@/features/services/services";
import { KindIcon } from "@/features/tools/icons";
import { useQuotas, type Quotas } from "@/features/usage/quotas";
import type { Project, Server, Session } from "@/lib/api";
import { ago } from "@/lib/format";
import { useLink } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, IconButton, Menu } from "@/ui";
import { Shore } from "@/ui/Water";
import { AccountLine } from "./AccountLine";
import { Agents } from "./Agents";
import { useCan } from "./data";
import { families, homeOf, isActive, labelOf, type View } from "./layout";
import { NewSessionItems, type Launch } from "./NewSession";
import { ServerSwitch } from "./Servers";
import { SessionMenu } from "./SessionMenu";
import css from "./shell.module.css";

const text = t.shell;
const RECENT = 8;

export function Sidebar({
  server,
  servers,
  sessions,
  projects,
  apps,
  view,
  reading,
  onShow,
  onAgent,
  onLaunch,
  onApart,
  onInstall,
  onReopen,
  onSwitch,
  onAddProject,
  onHide,
  onServer,
  onAddServer,
}: {
  server: Server;
  servers: Server[];
  sessions: Session[];
  projects: Project[];
  apps: Apps;
  view: View;
  /** Sous-agent affiché dans la session à l'écran. */
  reading: string | undefined;
  onShow: (view: View) => void;
  onAgent: (session: Session, agent: string | undefined) => void;
  onLaunch: (launch: Launch) => void;
  /** Ouvrir une session dans une copie du projet, ou à la tête d'une équipe. */
  onApart: (project: Project) => void;
  onInstall: () => void;
  onReopen: (session: Session) => void;
  onSwitch: (session: Session) => void;
  onAddProject: () => void;
  onHide: () => void;
  onServer: (id: string) => void;
  onAddServer: () => void;
}) {
  const status = useLink(server.id);
  const quotas = useQuotas(server.id);
  const pulls = usePulls(server.id);
  const asked = group(pulls.data).asked.length;
  const incident = useServices(server.id).data?.some(failing);
  // La ligne de l'écran affiché reste visible, même choisie ailleurs que dans cette barre.
  const list = useRef<HTMLDivElement>(null);
  const place = "id" in view ? view.id : view.kind;
  useEffect(() => {
    list.current?.querySelector("[aria-current]")?.scrollIntoView({ block: "nearest" });
  }, [place, sessions.length]);
  const [all, setAll] = useState(false);
  const can = useCan(server.id);
  const inside = new Map<string, Session[]>();
  const outside: Session[] = [];
  for (const session of sessions) {
    const project = homeOf(session, projects);
    if (project) inside.set(project.id, [...(inside.get(project.id) ?? []), session]);
    else outside.push(session);
  }
  // Les plus récents d'abord, plus ceux qui servent en ce moment. Affichés par ordre alphabétique :
  // une ligne ne change pas de place quand on y ouvre une session.
  const selected = view.kind === "project" ? view.id : undefined;
  const serving = new Set(apps.list.map((port) => port.project_id));
  const shown = projects
    .filter(
      ({ id }, index) =>
        all || index < RECENT || inside.has(id) || id === selected || serving.has(id),
    )
    .sort((a, b) => a.name.localeCompare(b.name, "fr", { numeric: true }));
  const rest = projects.length - shown.length;
  const row = (session: Session, team: Session[] = [], lead?: Session) => (
    <SessionRow
      key={session.id}
      server={server.id}
      session={session}
      current={view.kind === "session" && view.id === session.id}
      known={status.state !== "offline"}
      reading={reading}
      onAgent={(agent) => onAgent(session, agent)}
      onShow={() => onShow({ kind: "session", id: session.id })}
      onReopen={() => onReopen(session)}
      // Le compte d'une équipe se lit une fois, sur celle qui la dirige.
      quotas={lead && lead.account_id === session.account_id ? undefined : quotas}
      onSwitch={() => onSwitch(session)}
      onUsage={() => onShow({ kind: "usage" })}
    >
      {team.length > 0 && (
        <ul className={css.team} aria-label={text.session.team(labelOf(session))}>
          {team.map((member) => row(member, [], session))}
        </ul>
      )}
    </SessionRow>
  );
  const rows = (list: Session[]) => families(list).map(({ session, team }) => row(session, team));

  return (
    <nav className={css.sidebar} aria-label={text.nav.label}>
      <Shore selector="[aria-current=page]" />
      <div className={css.top} data-tauri-drag-region>
        <IconButton label={text.nav.hide} combo="mod+b" onClick={onHide}>
          <SidebarSimple size={17} />
        </IconButton>
      </div>
      <ServerSwitch server={server} servers={servers} onServer={onServer} onAdd={onAddServer} />
      <div ref={list} className={css.scroll} data-shore-list>
        <div className={css.group}>
          <h2>{text.nav.projects}</h2>
          <IconButton label={text.nav.addProject} onClick={onAddProject}>
            <FolderSimplePlus size={16} />
          </IconButton>
        </div>
        <ul>
          {shown.map((project) => (
            <li key={project.id}>
              <div className={css.row}>
                <button
                  type="button"
                  aria-current={project.id === selected ? "page" : undefined}
                  onClick={() => onShow({ kind: "project", id: project.id })}
                >
                  <Folder size={16} aria-hidden="true" />
                  <span className={css.name}>{project.name}</span>
                  <Changes project={project} />
                </button>
                <span className={css.more}>
                  <Menu
                    trigger={
                      <Button
                        variant="plain"
                        size="square"
                        aria-label={text.session.newIn(project.name)}
                      >
                        <Plus size={15} />
                      </Button>
                    }
                  >
                    <NewSessionItems
                      server={server.id}
                      cwd={project.path}
                      launch={onLaunch}
                      onInstall={onInstall}
                      onApart={project.git?.head ? () => onApart(project) : undefined}
                    />
                  </Menu>
                </span>
              </div>
              <PortRows className={css.apps} apps={apps} list={appsOf(apps.list, project)} />
              {inside.has(project.id) && (
                <ul className={css.sessions}>{rows(inside.get(project.id) ?? [])}</ul>
              )}
            </li>
          ))}
        </ul>
        {(rest > 0 || (all && projects.length > RECENT)) && (
          <Button variant="plain" onClick={() => setAll(!all)}>
            {all ? text.nav.fewer : text.nav.allProjects(rest)}
          </Button>
        )}
        {outside.length > 0 && (
          <>
            <div className={css.group}>
              <h2>{text.nav.outside}</h2>
            </div>
            <ul>{rows(outside)}</ul>
          </>
        )}
      </div>
      <div className={css.foot}>
        {can("digest") && (
          <Link current={view.kind === "today"} onClick={() => onShow({ kind: "today" })}>
            <CalendarBlank size={16} aria-hidden="true" />
            {text.nav.today}
          </Link>
        )}
        {can("routines") && (
          <Link current={view.kind === "routines"} onClick={() => onShow({ kind: "routines" })}>
            <Clock size={16} aria-hidden="true" />
            {text.nav.routines}
          </Link>
        )}
        {pulls.data && pulls.data.access !== "no_repository" && (
          <Link
            current={view.kind === "pulls" || view.kind === "pull" || view.kind === "issue"}
            onClick={() => onShow({ kind: "pulls" })}
          >
            <GitPullRequest size={16} aria-hidden="true" />
            <span className={css.name}>{text.nav.pulls}</span>
            {asked > 0 && (
              <span className={css.meta} data-tone="waiting">
                {text.nav.toReview(asked)}
              </span>
            )}
          </Link>
        )}
        <Link current={view.kind === "usage"} onClick={() => onShow({ kind: "usage" })}>
          <ChartBar size={16} aria-hidden="true" />
          {text.nav.usage}
        </Link>
        <Link current={view.kind === "library"} onClick={() => onShow({ kind: "library" })}>
          <GraduationCap size={16} aria-hidden="true" />
          {text.nav.library}
        </Link>
        <Link current={view.kind === "config"} onClick={() => onShow({ kind: "config" })}>
          <PlugsConnected size={16} aria-hidden="true" />
          {text.nav.config}
        </Link>
        <Link current={view.kind === "services"} onClick={() => onShow({ kind: "services" })}>
          <Heartbeat size={16} aria-hidden="true" />
          <span className={css.name}>{text.nav.services}</span>
          {incident && (
            <span className={css.meta} data-tone="warn">
              {text.nav.incident}
            </span>
          )}
        </Link>
        <Link current={view.kind === "settings"} onClick={() => onShow({ kind: "settings" })}>
          <Gear size={16} aria-hidden="true" />
          {text.nav.settings}
        </Link>
      </div>
    </nav>
  );
}

function Link({
  current,
  onClick,
  children,
}: {
  current: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      className={css.link}
      aria-current={current ? "page" : undefined}
      onClick={onClick}
    >
      {children}
    </button>
  );
}

function Changes({ project }: { project: Project }) {
  const { git } = project;
  if (!git) return null;
  const count = git.modified + git.staged + git.untracked + git.conflicted;
  return (
    <span className={css.meta} title={count ? text.nav.changes(count) : undefined}>
      {count > 0 ? <span aria-hidden="true">{text.nav.changesShort(count)}</span> : git.branch}
      {count > 0 && <span className="visually-hidden">{text.nav.changes(count)}</span>}
    </span>
  );
}

function SessionRow({
  server,
  session,
  current,
  known,
  reading,
  onShow,
  onAgent,
  onReopen,
  quotas,
  onSwitch,
  onUsage,
  children,
}: {
  server: string;
  session: Session;
  current: boolean;
  /** Faux hors ligne : l'activité affichée date d'avant la coupure. */
  known: boolean;
  reading: string | undefined;
  onShow: () => void;
  onAgent: (agent: string | undefined) => void;
  onReopen: () => void;
  quotas: Quotas | undefined;
  onSwitch: () => void;
  onUsage: () => void;
  /** Son équipe. */
  children: ReactNode;
}) {
  const interrupted = session.state === "interrupted";
  const live = isActive(session);
  const { queued = 0, queue_hold } = session;
  const held = queued > 0 && queue_hold ? text.session.held[queue_hold] : "";
  const activity = live
    ? text.session.active
    : session.last_activity_ms != null
      ? ago(session.last_activity_ms)
      : "";
  const meta = interrupted
    ? text.session.interrupted
    : session.waiting
      ? text.session.waiting
      : queued > 0
        ? `${held === "" ? activity : held} +${queued}`.trim()
        : activity;
  return (
    <li>
      <div className={css.row}>
        <button type="button" aria-current={current ? "page" : undefined} onClick={onShow}>
          <KindIcon of={session} />
          <span className={css.name}>{labelOf(session)}</span>
          <span
            className={css.meta}
            title={
              session.waiting
                ? text.session.waitingHint
                : queued > 0
                  ? text.session.queued(queued)
                  : undefined
            }
            data-tone={
              interrupted
                ? "warn"
                : session.waiting
                  ? "waiting"
                  : live && known && !held
                    ? "live"
                    : undefined
            }
          >
            {meta}
          </span>
        </button>
        <span className={css.more}>
          <SessionMenu
            server={server}
            session={session}
            onReopen={onReopen}
            onSwitch={onSwitch}
            trigger={
              <Button
                variant="plain"
                size="square"
                aria-label={text.session.actions(labelOf(session))}
              >
                <DotsThree size={18} weight="bold" />
              </Button>
            }
          />
        </span>
      </div>
      {quotas && (
        <AccountLine session={session} quotas={quotas} onSwitch={onSwitch} onUsage={onUsage} />
      )}
      <Agents
        agents={session.agents ?? []}
        reading={current ? reading : undefined}
        onOpen={onAgent}
      />
      {children}
    </li>
  );
}
