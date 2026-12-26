import { Dialog as Base } from "@base-ui/react/dialog";
import {
  CalendarBlank,
  ChartBar,
  Clock,
  Folder,
  FolderSimplePlus,
  Gear,
  GitPullRequest,
  GraduationCap,
  HardDrives,
  Heartbeat,
  PlugsConnected,
  Plus,
} from "@phosphor-icons/react";
import { Command, defaultFilter } from "cmdk";
import { useState } from "react";
import { PortIcon } from "@/features/ports/PortButton";
import { placeOf, type Apps } from "@/features/ports/ports";
import { FOUND, Results } from "@/features/search/Results";
import { useSearch, type Found } from "@/features/search/search";
import { KindIcon } from "@/features/tools/icons";
import type { Project, Server, Session } from "@/lib/api";
import { t } from "@/lib/text";
import { Popup } from "@/ui";
import ui from "@/ui/ui.module.css";
import { useCan } from "./data";
import { homeOf, labelOf, type View } from "./layout";
import { useChoices, type Launch } from "./NewSession";
import css from "./shell.module.css";

const text = t.shell;

/**
 * La valeur d'une ligne est son genre puis son identifiant, qui ne se lit pas à l'écran : la
 * recherche étant approchée, un numéro de port y trouverait n'importe quelle session.
 * Ce que le serveur a trouvé n'est pas refiltré, et passe après toute commande qui correspond.
 */
const readable = (value: string, search: string, keywords?: string[]) =>
  value.startsWith(FOUND)
    ? Number.MIN_VALUE
    : defaultFilter(keywords?.length ? (value.split(" ")[0] ?? "") : value, search, keywords);

export function Palette({
  server,
  others,
  sessions,
  projects,
  apps,
  onShow,
  onLaunch,
  onNewSession,
  onAddProject,
  onServer,
  onAddServer,
  onConversation,
  onClose,
}: {
  server: string;
  others: Server[];
  sessions: Session[];
  projects: Project[];
  apps: Apps;
  onShow: (view: View) => void;
  onLaunch: (launch: Launch) => void;
  onNewSession: () => void;
  onAddProject: () => void;
  onServer: (id: string) => void;
  onAddServer: () => void;
  /** Conversation trouvée : sa session à montrer, ou à rouvrir. */
  onConversation: (found: Found) => void;
  onClose: () => void;
}) {
  const can = useCan(server);
  const choices = useChoices(server).filter((choice) => choice.ready);
  const searches = can("search");
  const [typed, setTyped] = useState("");
  const search = useSearch(server, typed, searches);
  const run = (action: () => void) => () => {
    onClose();
    action();
  };
  return (
    <Base.Root open onOpenChange={(open) => !open && onClose()}>
      <Base.Portal>
        <Base.Backdrop className={ui.backdrop} />
        <Popup className={`glass ${css.palette}`} aria-label={text.palette.label}>
          <Command loop label={text.palette.label} filter={readable}>
            <Command.Input
              autoFocus
              value={typed}
              onValueChange={setTyped}
              maxLength={200}
              placeholder={searches ? t.search.placeholder : text.palette.placeholder}
            />
            <Command.List>
              {/* La recherche dit elle-même ce qu'elle trouve ou non. */}
              {!search.active && <Command.Empty>{text.palette.empty}</Command.Empty>}
              {sessions.length > 0 && (
                <Command.Group heading={text.palette.sessions}>
                  {sessions.map((session) => (
                    <Command.Item
                      key={session.id}
                      value={`session ${session.id}`}
                      keywords={[
                        labelOf(session),
                        session.name,
                        homeOf(session, projects)?.name ?? "",
                      ]}
                      onSelect={run(() => onShow({ kind: "session", id: session.id }))}
                    >
                      <KindIcon of={session} />
                      <span className={css.name}>{labelOf(session)}</span>
                      <span className={css.meta}>{homeOf(session, projects)?.name}</span>
                    </Command.Item>
                  ))}
                </Command.Group>
              )}
              {projects.length > 0 && (
                <Command.Group heading={text.palette.projects}>
                  {projects.map((project) => (
                    <Command.Item
                      key={project.id}
                      value={`projet ${project.id}`}
                      keywords={[project.name]}
                      onSelect={run(() => onShow({ kind: "project", id: project.id }))}
                    >
                      <Folder size={16} aria-hidden="true" />
                      <span className={css.name}>{project.name}</span>
                      <span className={css.meta}>{project.git?.branch}</span>
                    </Command.Item>
                  ))}
                </Command.Group>
              )}
              {apps.list.length > 0 && (
                <Command.Group heading={text.ports.label}>
                  {apps.list.map((port) => {
                    const project = projects.find(({ id }) => id === port.project_id)?.name;
                    return (
                      <Command.Item
                        key={port.port}
                        value={`app ${port.port}`}
                        keywords={[
                          text.ports.openShort(placeOf(port)),
                          project ?? "",
                          `${port.port}`,
                        ]}
                        onSelect={run(() => apps.open(port))}
                      >
                        <PortIcon port={port} />
                        <span className={css.name}>
                          {text.ports.openShort(placeOf(port))}, {port.port}
                        </span>
                        <span className={css.meta}>{project}</span>
                      </Command.Item>
                    );
                  })}
                </Command.Group>
              )}
              {others.length > 0 && (
                <Command.Group heading={text.palette.servers}>
                  {others.map(({ id, name }) => (
                    <Command.Item
                      key={id}
                      value={`serveur ${id}`}
                      keywords={[name]}
                      onSelect={run(() => onServer(id))}
                    >
                      <HardDrives size={16} aria-hidden="true" />
                      <span className={css.name}>{name}</span>
                    </Command.Item>
                  ))}
                </Command.Group>
              )}
              <Command.Group heading={text.palette.actions}>
                <Command.Item onSelect={run(onNewSession)}>
                  <Plus size={16} aria-hidden="true" />
                  {text.session.new}
                </Command.Item>
                <Command.Item onSelect={run(onAddProject)}>
                  <FolderSimplePlus size={16} aria-hidden="true" />
                  {text.nav.addProject}
                </Command.Item>
                <Command.Item onSelect={run(onAddServer)}>
                  <HardDrives size={16} aria-hidden="true" />
                  {text.servers.add}
                </Command.Item>
                {can("digest") && (
                  <Command.Item onSelect={run(() => onShow({ kind: "today" }))}>
                    <CalendarBlank size={16} aria-hidden="true" />
                    {text.nav.today}
                  </Command.Item>
                )}
                {can("routines") && (
                  <Command.Item onSelect={run(() => onShow({ kind: "routines" }))}>
                    <Clock size={16} aria-hidden="true" />
                    {text.nav.routines}
                  </Command.Item>
                )}
                <Command.Item onSelect={run(() => onShow({ kind: "usage" }))}>
                  <ChartBar size={16} aria-hidden="true" />
                  {text.nav.usage}
                </Command.Item>
                <Command.Item onSelect={run(() => onShow({ kind: "library" }))}>
                  <GraduationCap size={16} aria-hidden="true" />
                  {text.nav.library}
                </Command.Item>
                <Command.Item onSelect={run(() => onShow({ kind: "config" }))}>
                  <PlugsConnected size={16} aria-hidden="true" />
                  {text.nav.config}
                </Command.Item>
                <Command.Item onSelect={run(() => onShow({ kind: "pulls" }))}>
                  <GitPullRequest size={16} aria-hidden="true" />
                  {text.nav.pulls}
                </Command.Item>
                <Command.Item onSelect={run(() => onShow({ kind: "services" }))}>
                  <Heartbeat size={16} aria-hidden="true" />
                  {text.nav.services}
                </Command.Item>
                <Command.Item onSelect={run(() => onShow({ kind: "settings" }))}>
                  <Gear size={16} aria-hidden="true" />
                  {text.nav.settings}
                </Command.Item>
                {projects.flatMap((project) =>
                  choices.map((choice) => (
                    <Command.Item
                      key={`${project.id} ${choice.key}`}
                      value={`ouvrir ${project.id} ${choice.key}`}
                      keywords={[choice.name, project.name]}
                      onSelect={run(() =>
                        onLaunch({
                          kind: choice.kind,
                          assistant: choice.assistant,
                          cwd: project.path,
                          account: choice.account,
                        }),
                      )}
                    >
                      <KindIcon of={choice} />
                      {text.palette.newIn(choice.name, project.name)}
                      {choice.advice && (
                        <span className={css.advised}>{t.usage.quota.advised}</span>
                      )}
                    </Command.Item>
                  )),
                )}
              </Command.Group>
              <Results
                search={search}
                projects={projects}
                onSelect={(found) => run(() => onConversation(found))()}
              />
            </Command.List>
          </Command>
        </Popup>
      </Base.Portal>
    </Base.Root>
  );
}
