import { FolderSimple, GitBranch, GitDiff, LinkSimple, Plus, Trash } from "@phosphor-icons/react";
import { useState } from "react";
import { useHealth, useHome } from "@/app/data";
import { isActive, labelOf, type View } from "@/app/layout";
import { NewSessionItems, type Launch } from "@/app/NewSession";
import { Page, Section } from "@/app/Page";
import { PortButtons } from "@/features/ports/PortButton";
import { appsIn, type Apps } from "@/features/ports/ports";
import type { Preset } from "@/features/routines/plan";
import { group, usePulls } from "@/features/pulls/pulls";
import { PullRows, type OpenPull } from "@/features/pulls/PullsView";
import { KindIcon } from "@/features/tools/icons";
import { ProjectUsage } from "@/features/usage/Projects";
import type { Project, Schemas, Session } from "@/lib/api";
import { ago, tilde } from "@/lib/format";
import { useAction } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, Dialog, Disclosure, FailureNotice, IconButton, Menu, Spinner } from "@/ui";
import { Files, removeCopy, syncText, useBranches, useDetail } from "./git";
import { Graph } from "./Graph";
import css from "./projects.module.css";

const text = t.shell.project;

export function ProjectView({
  server,
  project,
  sessions,
  apps,
  onShow,
  onLaunch,
  onApart,
  onInstall,
  onPull,
  onPlan,
}: {
  server: string;
  project: Project;
  sessions: Session[];
  apps: Apps;
  onShow: (view: View) => void;
  onLaunch: (launch: Launch) => void;
  onApart: (project: Project) => void;
  onInstall: () => void;
  onPull: OpenPull;
  onPlan: (preset: Preset) => void;
}) {
  const home = useHome(server);
  const { data: health } = useHealth(server);
  const can = (capability: string) => health?.capabilities.includes(capability) ?? false;
  const copies = can("projects.copies");
  const [removed, setRemoved] = useState<Schemas["Worktree"]>();
  const detail = useDetail(server, project.id);
  const git = detail.data?.git ?? project.git;
  const { asked, mine, others } = group(usePulls(server).data, project.id);
  const pulls = [...asked, ...mine, ...others].slice(0, 5);
  return (
    <Page
      title={project.name}
      actions={
        <>
          {can("routines") && (
            <Button onClick={() => onPlan({ cwd: project.path })}>{t.routines.program}</Button>
          )}
          <Menu
            align="end"
            trigger={
              <Button variant="primary">
                <Plus size={15} aria-hidden="true" />
                {t.shell.session.new}
              </Button>
            }
          >
            <NewSessionItems
              server={server}
              cwd={project.path}
              launch={onLaunch}
              onInstall={onInstall}
              onApart={project.git?.head ? () => onApart(project) : undefined}
            />
          </Menu>
        </>
      }
    >
      <div className={css.facts}>
        <span>
          <FolderSimple size={15} aria-hidden="true" />
          <code>{tilde(project.path, home)}</code>
          <PortButtons apps={apps} list={appsIn(apps.list, project, project.path)} />
        </span>
        {git && (
          <span>
            <GitBranch size={15} aria-hidden="true" />
            {git.branch ?? text.detached}, {syncText(git).toLowerCase()}
          </span>
        )}
        {detail.data?.remote_url && (
          <span>
            <LinkSimple size={15} aria-hidden="true" />
            <code>{detail.data.remote_url}</code>
          </span>
        )}
      </div>
      {detail.error && <FailureNotice failure={detail.error} />}
      {sessions.length > 0 && (
        <Section title={text.sessions}>
          <ul className={css.rows}>
            {sessions.map((session) => (
              <li key={session.id}>
                <button type="button" onClick={() => onShow({ kind: "session", id: session.id })}>
                  <KindIcon of={session} />
                  <span className={css.main}>{labelOf(session)}</span>
                  <span className={css.side}>
                    {isActive(session)
                      ? t.shell.session.active
                      : session.last_activity_ms && ago(session.last_activity_ms)}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </Section>
      )}
      {pulls.length > 0 && (
        <Section title={t.pulls.title}>
          <PullRows list={pulls} onOpen={onPull} />
        </Section>
      )}
      <ProjectUsage server={server} project={project.id} />
      {git ? (
        <>
          <Section
            title={text.changes}
            actions={
              can("projects.commit") &&
              Boolean(detail.data?.files.length) && (
                <Button onClick={() => onShow({ kind: "review", project: project.id })}>
                  {t.review.open}
                </Button>
              )
            }
          >
            {detail.data ? <Files detail={detail.data} /> : !detail.error && <Spinner />}
          </Section>
          <Section title={text.history}>
            <Graph server={server} project={detail.data ?? project} limit={24} />
          </Section>
          <Branches server={server} project={project.id} />
          {(detail.data?.worktrees.length ?? 0) > 1 && (
            <Section title={text.worktrees}>
              <ul className={css.rows}>
                {detail.data?.worktrees.map((tree) => (
                  <li key={tree.path}>
                    <code className={css.main}>{tilde(tree.path, home)}</code>
                    <span className={css.side}>
                      {tree.branch ?? text.detached}
                      {tree.main && `, ${text.main}`}
                    </span>
                    {/* Celui du dossier principal est déjà en haut de la page. */}
                    {!tree.main && (
                      <PortButtons apps={apps} list={appsIn(apps.list, project, tree.path)} />
                    )}
                    {!tree.main && can("projects.commit") && (
                      <IconButton
                        label={t.review.copy(copyName(tree))}
                        onClick={() =>
                          onShow({ kind: "review", project: project.id, folder: tree.path })
                        }
                      >
                        <GitDiff size={15} />
                      </IconButton>
                    )}
                    {!tree.main && copies && (
                      <IconButton
                        label={text.removeCopy(copyName(tree))}
                        onClick={() => setRemoved(tree)}
                      >
                        <Trash size={15} />
                      </IconButton>
                    )}
                  </li>
                ))}
              </ul>
            </Section>
          )}
        </>
      ) : (
        <p className={css.quiet}>{text.notGit}</p>
      )}
      {removed && (
        <RemoveCopy
          server={server}
          project={project.id}
          tree={removed}
          onClose={() => setRemoved(undefined)}
        />
      )}
    </Page>
  );
}

const copyName = (tree: Schemas["Worktree"]) =>
  tree.branch ?? tree.path.slice(tree.path.lastIndexOf("/") + 1);

function RemoveCopy({
  server,
  project,
  tree,
  onClose,
}: {
  server: string;
  project: string;
  tree: Schemas["Worktree"];
  onClose: () => void;
}) {
  const remove = useAction(() => removeCopy(server, project, tree.path));
  return (
    <Dialog
      open
      onClose={onClose}
      title={text.removeCopyTitle(copyName(tree))}
      footer={
        <>
          <Button onClick={onClose} autoFocus>
            {t.common.cancel}
          </Button>
          <Button
            variant="danger"
            busy={remove.isPending}
            onClick={() => remove.mutate(undefined, { onSuccess: onClose })}
          >
            {text.removeCopyAction}
          </Button>
        </>
      }
    >
      <p>{text.removeCopyBody}</p>
      {remove.error && <FailureNotice failure={remove.error} />}
    </Dialog>
  );
}

function Branches({ server, project }: { server: string; project: string }) {
  const { data, error } = useBranches(server, project);
  const local = data?.filter((branch) => !branch.remote) ?? [];
  const remote = data?.filter((branch) => branch.remote) ?? [];
  const list = (branches: typeof local) => (
    <ul className={css.rows}>
      {branches.map((branch) => (
        <li key={branch.name}>
          <GitBranch size={15} aria-hidden="true" />
          <span className={css.main}>
            {branch.name}
            {branch.current && <span className={css.quiet}>, {text.current}</span>}
          </span>
          <span className={css.side}>
            {!branch.remote && `${syncText(branch)}, `}
            {branch.last_commit && ago(branch.last_commit.committed_at_ms)}
          </span>
        </li>
      ))}
    </ul>
  );
  if (!error && local.length + remote.length === 0) return null;
  return (
    <Section title={text.branches}>
      {error && <FailureNotice failure={error} />}
      {list(local)}
      {remote.length > 0 && (
        <Disclosure label={`${text.remoteBranches} (${remote.length})`}>{list(remote)}</Disclosure>
      )}
    </Section>
  );
}
