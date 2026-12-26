import {
  ChatCircle,
  GitDiff,
  MagnifyingGlass,
  Plus,
  SidebarSimple,
  TerminalWindow,
} from "@phosphor-icons/react";
import { useCallback, useEffect, useRef, useState } from "react";
import { ConfigView } from "@/features/config/ConfigView";
import { LibraryView } from "@/features/library/LibraryView";
import { NewsDialog } from "@/features/news/NewsDialog";
import { installed, type News } from "@/features/news/notes";
import type { useNews } from "@/features/news/useNews";
import { AddProject } from "@/features/projects/AddProject";
import { useApps } from "@/features/ports/ports";
import { GitPanel } from "@/features/projects/GitPanel";
import { ProjectView } from "@/features/projects/ProjectView";
import { IssueView } from "@/features/issues/IssueView";
import { PullsView } from "@/features/pulls/PullsView";
import { PullView } from "@/features/pulls/PullView";
import { ReviewView } from "@/features/review/ReviewView";
import { plan, type Preset } from "@/features/routines/plan";
import { RoutinesView } from "@/features/routines/RoutinesView";
import type { Found } from "@/features/search/search";
import { ServicesView } from "@/features/services/ServicesView";
import { TodayView } from "@/features/today/TodayView";
import { SettingsView } from "@/features/settings/SettingsView";
import { UsageView } from "@/features/usage/UsageView";
import type { Project, Server, Session } from "@/lib/api";
import { api, client, useAction, useLink } from "@/lib/server";
import { useMedia } from "@/lib/media";
import { isAppShortcut } from "@/lib/shortcuts";
import { t } from "@/lib/text";
import { transport } from "@/lib/transport";
import { Button, Empty, Ends, FailureNotice, IconButton } from "@/ui";
import { Drop } from "@/ui/Water";
import { Banner } from "./Banner";
import { useHealth, useProjects, useSessions } from "./data";
import {
  chats,
  inChat,
  inMode,
  isActive,
  closeTab,
  homeOf,
  modeOf,
  setMode,
  show,
  stepTab,
  useLayout,
  type Mode,
  type View,
} from "./layout";
import { NewSessionDialog, useLaunch } from "./NewSession";
import { Palette } from "./Palette";
import css from "./shell.module.css";
import { Linked } from "./Servers";
import { gather, SessionStage } from "./SessionStage";
import { Sidebar } from "./Sidebar";
import { SwitchAccount } from "./SwitchAccount";
import { Tabs } from "./Tabs";
import { UpdateCard } from "./UpdateCard";
import { useAgentUpdate, useAppUpdate } from "./updates";

const text = t.shell;
const NO_SESSION: Session[] = [];

type Overlay = "palette" | "session" | "project";

export function Shell({
  server,
  servers,
  news,
  onServer,
  onAddServer,
}: {
  server: Server;
  /** Tous ceux que ce Mac connaît, configurés ou non. */
  servers: Server[];
  /** Nouveautés à annoncer après une mise à jour. */
  news: ReturnType<typeof useNews>;
  onServer: (id: string) => void;
  onAddServer: () => void;
}) {
  const [layout, change] = useLayout(server.id);
  const [overlay, setOverlay] = useState<Overlay>();
  const appUpdate = useAppUpdate();
  const agentUpdate = useAgentUpdate(server.id);
  const link = useLink(server.id);
  const narrow = useMedia("(max-width: 960px)");
  const list = useSessions(server.id);
  const projects = useProjects(server.id).data ?? [];
  const sessions = list.data ?? NO_SESSION;

  const { view } = layout;
  const go = useCallback((next: View) => change((now) => show(now, next)), [change]);
  // Depuis une demande enregistrée ou un projet : le réglage d'une tâche s'ouvre prérempli.
  const program = (preset: Preset) => {
    plan(preset);
    go({ kind: "routines" });
  };
  // Une session vient d'être créée : la liste ne la connaît pas encore.
  const opened = useCallback(
    (session: Session) => {
      client.setQueryData<Session[]>([server.id, "sessions", "/v1/sessions"], (known = []) =>
        known.some((other) => other.id === session.id)
          ? known.map((other) => (other.id === session.id ? session : other))
          : [...known, session],
      );
      go({ kind: "session", id: session.id });
    },
    [go, server.id],
  );
  // Lancée ici, une session s'éveille sous les yeux ; retrouvée, elle est déjà là.
  const [waking, setWaking] = useState<string>();
  const launch = useLaunch(server.id, (session, mode) => {
    setWaking(session.id);
    if (mode) change((now) => setMode(now, session.id, mode));
    opened(session);
    gather(overlay === "session");
  });
  // Sous-agent lu dans chaque session : choisi dans le chat ou depuis la barre latérale.
  const [reading, setReading] = useState<Record<string, string | undefined>>({});
  const read = (id: string, agent: string | undefined) =>
    setReading((now) => ({ ...now, [id]: agent }));
  // Rouverte sans avoir été interrompue, une session garde son état : son terminal, lui, est neuf.
  const [reopened, setReopened] = useState<Record<string, number>>({});
  const restarted = (next: Session) => {
    setReopened((now) => ({ ...now, [next.id]: (now[next.id] ?? 0) + 1 }));
    opened(next);
  };
  const reopen = useAction((session: Session) =>
    api<Session>(server.id, "POST", `/v1/sessions/${session.id}/reopen`).then(restarted),
  );
  // Projet dont une copie est demandée depuis un menu.
  const [apart, setApart] = useState<Project>();
  const openApart = (project: Project) => {
    setApart(project);
    setOverlay("session");
  };
  const [switching, setSwitching] = useState<{ id: string; account?: string }>();
  const moving = sessions.find((item) => item.id === switching?.id);
  // Une conversation passée reprend dans son dossier et avec son compte, choisis par l'agent.
  const resume = useAction(({ kind, conversation_id, account_id }: Found) =>
    api<Session>(server.id, "POST", "/v1/conversations/open", {
      kind,
      conversation_id,
      account_id,
    }).then((session) => {
      if (chats(session.kind)) change((now) => setMode(now, session.id, "chat"));
      opened(session);
    }),
  );

  // Les onglets d'une session terminée, ici ou depuis un autre appareil, disparaissent.
  const tabs = layout.tabs.flatMap((id) => sessions.find((session) => session.id === id) ?? []);
  const lost = list.isSuccess && layout.tabs.length > tabs.length;
  useEffect(() => {
    if (!lost) return;
    const alive = new Set(sessions.map((session) => session.id));
    change((now) =>
      now.tabs.filter((id) => !alive.has(id)).reduce((next, id) => closeTab(next, id), now),
    );
  }, [lost, sessions, change]);

  const session = view.kind === "session" ? tabs.find((tab) => tab.id === view.id) : undefined;
  const project =
    view.kind === "project"
      ? projects.find((item) => item.id === view.id)
      : session && homeOf(session, projects);
  const reviewed =
    view.kind === "review" ? projects.find((item) => item.id === view.project) : undefined;
  const canCommit = useHealth(server.id).data?.capabilities.includes("projects.commit");
  const pullProject =
    view.kind === "pull" ? projects.find((item) => item.id === view.project) : undefined;
  const openPull = (project: string, number: number) => go({ kind: "pull", project, number });
  const issueProject =
    view.kind === "issue" ? projects.find((item) => item.id === view.project) : undefined;
  const [peeking, setPeeking] = useState(false);
  const inspecting = narrow ? peeking : layout.inspector;
  const inspected = Boolean(session && project?.git && inspecting);

  const act = (id: string) => {
    // Une fenêtre ouverte garde la main : ⌘W n'y ferme pas l'onglet caché derrière.
    if (overlay !== "palette" && document.querySelector("[role=dialog]")) return;
    if (id.startsWith("tab-")) {
      const tab = tabs[Number(id.slice(4)) - 1];
      if (tab) go({ kind: "session", id: tab.id });
      return;
    }
    if (id === "palette") setOverlay((open) => (open === "palette" ? undefined : "palette"));
    else if (id === "search") setOverlay("palette");
    else if (id === "session") setOverlay("session");
    else if (id === "terminal") launch.mutate({ kind: "shell", cwd: project?.path });
    else if (id === "close" && session) change((now) => closeTab(now, session.id));
    else if (id === "mode" && session && chats(session.kind)) {
      change((now) =>
        setMode(now, session.id, modeOf(now, session) === "chat" ? "terminal" : "chat"),
      );
    } else if (id === "sidebar") change((now) => ({ ...now, sidebar: !now.sidebar }));
    else if (id === "inspector") {
      if (narrow) setPeeking(!peeking);
      else change((now) => ({ ...now, inspector: !now.inspector }));
    } else if (id === "settings") go({ kind: "settings" });
    else if (id === "previous") change((now) => stepTab(now, -1));
    else if (id === "next") change((now) => stepTab(now, 1));
    else if (id === "update") {
      go({ kind: "settings" });
      void appUpdate.check.refetch();
    } else if (id === "find") {
      window.dispatchEvent(new Event("relay:find"));
    } else if (id === "dictate") {
      window.dispatchEvent(new Event("relay:dictate"));
    }
  };
  // Un raccourci peut arriver deux fois : par la page et par le menu du Mac.
  const last = useRef({ id: "", at: 0 });
  const once = (id: string) => {
    const now = performance.now();
    if (last.current.id === id && now - last.current.at < 120) return;
    last.current = { id, at: now };
    act(id);
  };
  const run = useRef(once);
  // Choisie dans la barre de menus. Celle d'un autre serveur arrive par `App`, qui en change.
  const choose = (chosen: { server: string; session: string; mode?: Mode | null }) => {
    if (chosen.server !== server.id) return;
    const { session: id, mode } = chosen;
    if (mode) change((now) => inMode(now, id, mode));
    go({ kind: "session", id });
  };
  const open = useRef(choose);
  useEffect(() => {
    run.current = once;
    open.current = choose;
  });
  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      const shortcut = isAppShortcut(event);
      if (!shortcut) return;
      event.preventDefault();
      if (!event.repeat) run.current(shortcut);
    };
    window.addEventListener("keydown", press, { capture: true });
    let stop: (() => void) | undefined;
    void transport().then((app) => {
      stop = app.onEvent((event) => {
        if (event.type === "menu") run.current(event.id);
        if (event.type === "open") open.current(event);
      });
    });
    return () => {
      window.removeEventListener("keydown", press, { capture: true });
      stop?.();
    };
  }, []);

  // Fermer le dernier onglet retire l'élément actif : la suite est le bouton de l'accueil.
  const home = useRef<HTMLDivElement>(null);
  const shown = session?.id;
  const previous = useRef(shown);
  useEffect(() => {
    if (previous.current && !shown && document.activeElement === document.body) {
      home.current?.querySelector("button")?.focus();
    }
    previous.current = shown;
  }, [shown]);

  // D'elles-mêmes, les nouveautés ne passent jamais par-dessus une autre fenêtre.
  const [reread, setReread] = useState<{ news: News; installed: boolean }>();
  const announced = !reread && !overlay && !moving ? news.pending : undefined;
  const { seen } = news;
  useEffect(() => {
    if (announced) seen();
  }, [announced, seen]);
  const whatsNew = announced ?? reread?.news;

  const mode = session && modeOf(layout, session);
  const awake = useCallback(() => undefined, []);
  const install = () => go({ kind: "settings" });
  const apps = useApps(server.id);
  const unseen = launch.error ?? reopen.error ?? resume.error ?? apps.error;
  return (
    <div
      className={css.window}
      data-wide={!layout.sidebar || undefined}
      data-solid={session ? true : undefined}
    >
      {servers.map(({ id, step }) => step === "done" && <Linked key={id} server={id} />)}
      {layout.sidebar && (
        <Sidebar
          server={server}
          servers={servers}
          onServer={onServer}
          onAddServer={onAddServer}
          sessions={sessions}
          projects={projects}
          apps={apps}
          view={view}
          reading={session && mode === "chat" ? reading[session.id] : undefined}
          onShow={go}
          onAgent={({ id }, agent) => {
            read(id, agent);
            change((now) => inChat(show(now, { kind: "session", id }), id));
          }}
          onLaunch={launch.mutate}
          onApart={openApart}
          onInstall={install}
          onReopen={reopen.mutate}
          onSwitch={({ id }) => setSwitching({ id })}
          onAddProject={() => setOverlay("project")}
          onHide={() => act("sidebar")}
        />
      )}
      <div className={css.main} data-shore-sheet>
        <div className={css.strip} data-tauri-drag-region>
          {!layout.sidebar && (
            <div className={`glass ${css.tools}`}>
              <IconButton label={text.nav.show} combo="mod+b" onClick={() => act("sidebar")}>
                <SidebarSimple size={17} />
              </IconButton>
            </div>
          )}
          <Tabs
            sessions={tabs}
            projects={projects}
            current={session?.id}
            onSelect={(id) => go({ kind: "session", id })}
            onClose={(id) => change((now) => closeTab(now, id))}
          />
          <div className={`glass ${css.tools} ${css.start}`}>
            <IconButton
              label={text.session.new}
              combo="mod+n"
              onClick={() => setOverlay("session")}
            >
              <Plus size={16} />
            </IconButton>
            <IconButton label={text.nav.goTo} combo="mod+k" onClick={() => setOverlay("palette")}>
              <MagnifyingGlass size={16} />
            </IconButton>
          </div>
          {session && chats(session.kind) && (
            <div
              className={`glass ${css.tools} ${css.modes}`}
              role="radiogroup"
              aria-label={text.session.mode}
            >
              <Drop selector="[aria-checked=true]" />
              {(["chat", "terminal"] as Mode[]).map((option) => (
                <IconButton
                  key={option}
                  label={text.session.modes[option]}
                  combo={option === mode ? undefined : "mod+j"}
                  role="radio"
                  aria-checked={option === mode}
                  onClick={() => change((now) => setMode(now, session.id, option))}
                >
                  {option === "chat" ? <ChatCircle size={17} /> : <TerminalWindow size={17} />}
                </IconButton>
              ))}
            </div>
          )}
          {session && project?.git && (
            <div className={`glass ${css.tools}`}>
              <IconButton
                label={text.session.inspector}
                combo="mod+i"
                aria-pressed={inspecting}
                onClick={() => act("inspector")}
              >
                <GitDiff size={17} weight={inspecting ? "fill" : "regular"} />
              </IconButton>
            </div>
          )}
        </div>
        <Banner
          server={server.id}
          agent={agentUpdate}
          session={session}
          onSwitch={({ id }, account) => setSwitching({ id, account })}
          onServices={() => go({ kind: "services" })}
        />
        {/* Les réglages disent déjà la même chose. */}
        {layout.view.kind !== "settings" && (
          <UpdateCard
            app={appUpdate}
            onNotes={(latest) => setReread({ news: { latest, skipped: [] }, installed: false })}
          />
        )}
        <main className={css.panel} data-inspected={(inspected && !narrow) || undefined}>
          <div className={css.stack}>
            {tabs.map((tab) => (
              <div
                key={`${tab.id} ${tab.state} ${reopened[tab.id] ?? 0}`}
                className={css.layer}
                hidden={tab !== session}
              >
                <SessionStage
                  server={server.id}
                  session={tab}
                  project={homeOf(tab, projects)?.name}
                  active={tab === session}
                  mode={modeOf(layout, tab)}
                  waking={tab.id === waking}
                  agent={reading[tab.id]}
                  onAgent={(agent) => read(tab.id, agent)}
                  onAwake={awake}
                  onMode={(next) => change((now) => setMode(now, tab.id, next))}
                  onReopen={() => reopen.mutate(tab)}
                  onClose={() => change((now) => closeTab(now, tab.id))}
                  onSettings={install}
                />
              </div>
            ))}
            {!session && (
              <div className={css.layer}>
                {view.kind === "project" && project ? (
                  <ProjectView
                    key={project.id}
                    server={server.id}
                    project={project}
                    sessions={sessions.filter((item) => homeOf(item, projects)?.id === project.id)}
                    apps={apps}
                    onShow={go}
                    onLaunch={launch.mutate}
                    onApart={openApart}
                    onInstall={install}
                    onPull={openPull}
                    onPlan={program}
                  />
                ) : view.kind === "review" && reviewed ? (
                  <ReviewView
                    key={`${reviewed.id} ${view.folder}`}
                    server={server.id}
                    project={reviewed}
                    folder={view.folder}
                    session={tabs.find((tab) => tab.id === view.session)}
                    onBack={() =>
                      go(
                        tabs.some((tab) => tab.id === view.session)
                          ? { kind: "session", id: view.session ?? "" }
                          : { kind: "project", id: reviewed.id },
                      )
                    }
                    onAsk={(id) => change((now) => inChat(show(now, { kind: "session", id }), id))}
                  />
                ) : view.kind === "pull" && pullProject ? (
                  <PullView
                    key={`${pullProject.id} ${view.number}`}
                    server={server.id}
                    project={pullProject}
                    number={view.number}
                    onBack={() => go({ kind: "pulls" })}
                    onLaunch={launch.mutate}
                  />
                ) : view.kind === "issue" && issueProject ? (
                  <IssueView
                    key={`${issueProject.id} ${view.number}`}
                    server={server.id}
                    project={issueProject}
                    number={view.number}
                    onBack={() => go({ kind: "pulls", tab: "issues" })}
                    onPull={(number) => openPull(issueProject.id, number)}
                    onSession={(id) => go({ kind: "session", id })}
                    onStarted={opened}
                  />
                ) : view.kind === "pulls" || view.kind === "pull" || view.kind === "issue" ? (
                  <PullsView
                    server={server.id}
                    projects={projects}
                    tab={view.kind === "issue" ? "issues" : "tab" in view ? view.tab : undefined}
                    onTab={(tab) => go({ kind: "pulls", tab })}
                    onOpen={openPull}
                    onIssue={(project, number) => go({ kind: "issue", project, number })}
                  />
                ) : view.kind === "today" ? (
                  <TodayView server={server.id} sessions={sessions} onShow={go} onOpened={opened} />
                ) : view.kind === "routines" ? (
                  <RoutinesView server={server.id} onShow={go} />
                ) : view.kind === "usage" ? (
                  <UsageView
                    server={server.id}
                    onOpen={(id) => go({ kind: "session", id })}
                    onProject={(id) => go({ kind: "project", id })}
                    onAsk={(ask) => launch.mutate({ kind: "claude", mode: "chat", ...ask })}
                  />
                ) : view.kind === "library" ? (
                  <LibraryView server={server.id} />
                ) : view.kind === "config" ? (
                  <ConfigView server={server.id} />
                ) : view.kind === "services" ? (
                  <ServicesView server={server.id} />
                ) : view.kind === "settings" ? (
                  <SettingsView
                    server={server}
                    app={appUpdate}
                    agent={agentUpdate}
                    onNews={(version) => setReread({ news: installed(version), installed: true })}
                    onPlan={program}
                  />
                ) : (
                  <div ref={home} className={css.home}>
                    <div>
                      <Ends
                        joined={link.state === "online"}
                        mac={<strong>{t.setup.thisMac}</strong>}
                        server={<strong>{server.name}</strong>}
                      />
                    </div>
                    {projects.length === 0 ? (
                      <Empty
                        title={text.home.noProject}
                        action={
                          <Button variant="primary" onClick={() => setOverlay("project")}>
                            {text.nav.addProject}
                          </Button>
                        }
                      >
                        {text.home.noProjectBody}
                      </Empty>
                    ) : (
                      <Empty
                        title={text.home.noSession}
                        action={
                          <Button variant="primary" onClick={() => setOverlay("session")}>
                            {text.session.new}
                          </Button>
                        }
                      >
                        {text.home.noSessionBody}
                      </Empty>
                    )}
                  </div>
                )}
              </div>
            )}
            {resume.isPending && (
              <div className={`glass ${css.alert}`} role="status">
                {t.search.opening}
              </div>
            )}
            {unseen && !overlay && !resume.isPending && (
              <div className={`glass ${css.alert}`}>
                <FailureNotice
                  failure={unseen}
                  action={
                    <Button
                      variant="plain"
                      onClick={() => {
                        launch.reset();
                        reopen.reset();
                        resume.reset();
                        apps.reset();
                      }}
                    >
                      {t.common.close}
                    </Button>
                  }
                />
              </div>
            )}
          </div>
          {inspected && project && (
            <aside
              className={narrow ? `glass ${css.peek}` : css.inspector}
              aria-label={text.session.inspector}
            >
              <div>
                <GitPanel
                  server={server.id}
                  project={project}
                  folder={session?.project_path ? session.cwd : undefined}
                  apps={apps}
                  working={session !== undefined && isActive(session)}
                  onReview={
                    canCommit && session
                      ? () =>
                          go({
                            kind: "review",
                            project: project.id,
                            session: session.id,
                            ...(session.project_path && { folder: session.cwd }),
                          })
                      : undefined
                  }
                />
              </div>
            </aside>
          )}
        </main>
      </div>
      {whatsNew && (
        <NewsDialog
          news={whatsNew}
          places={
            reread?.installed === false
              ? undefined
              : { show: go, newSession: () => setOverlay("session") }
          }
          onClose={() => {
            setReread(undefined);
            news.close();
          }}
        />
      )}
      {overlay === "palette" && (
        <Palette
          server={server.id}
          others={servers.filter(({ id }) => id !== server.id)}
          onServer={onServer}
          onAddServer={onAddServer}
          sessions={sessions}
          projects={projects}
          apps={apps}
          onShow={go}
          onLaunch={launch.mutate}
          onNewSession={() => setOverlay("session")}
          onAddProject={() => setOverlay("project")}
          onConversation={(found) => {
            if (sessions.some(({ id }) => id === found.session_id)) {
              go({ kind: "session", id: found.session_id ?? "" });
            } else resume.mutate(found);
          }}
          onClose={() => setOverlay(undefined)}
        />
      )}
      {overlay === "session" && (
        <NewSessionDialog
          server={server.id}
          projects={projects}
          project={apart ?? project}
          apart={apart !== undefined}
          mode={layout.mode}
          launch={launch}
          onInstall={() => {
            setOverlay(undefined);
            install();
          }}
          onClose={() => {
            setOverlay(undefined);
            setApart(undefined);
            launch.reset();
          }}
        />
      )}
      {moving && (
        <SwitchAccount
          key={moving.id}
          server={server.id}
          session={moving}
          account={switching?.account}
          onSwitched={restarted}
          onClose={() => setSwitching(undefined)}
        />
      )}
      {overlay === "project" && (
        <AddProject
          server={server.id}
          onOpen={(id) => go({ kind: "project", id })}
          onClose={() => setOverlay(undefined)}
        />
      )}
    </div>
  );
}
