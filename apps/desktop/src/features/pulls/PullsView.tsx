import { GitMerge, GitPullRequest } from "@phosphor-icons/react";
import { useCan } from "@/app/data";
import { Page, Section } from "@/app/Page";
import { IssueList, type OpenIssue } from "@/features/issues/IssueList";
import type { Project, Pulls } from "@/lib/api";
import { ago, when } from "@/lib/format";
import { useAction, useLink } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, FailureNotice, Segments, Spinner } from "@/ui";
import { Access, Lead, useGitHubSignIn } from "./Access";
import { group, standing, toneOf, usePulls, type Found } from "./pulls";
import css from "./pulls.module.css";

const text = t.pulls;

export type OpenPull = (project: string, number: number) => void;

/** Ce que l'équipe propose, ce qui attend une relecture d'abord. Les tickets sont à côté. */
export function PullsView({
  server,
  projects,
  tab,
  onTab,
  onOpen,
  onIssue,
}: {
  server: string;
  projects: Project[];
  tab?: "issues" | undefined;
  onTab: (tab: "issues" | undefined) => void;
  onOpen: OpenPull;
  onIssue: OpenIssue;
}) {
  const tabbed = useCan(server)("issues") || tab === "issues";
  const tabs = tabbed && (
    <div className={css.tabs}>
      <Segments
        label={t.issues.tabs}
        value={tab ?? "pulls"}
        options={[
          { value: "pulls", label: text.title },
          { value: "issues", label: t.issues.tab },
        ]}
        onChange={(value) => onTab(value === "issues" ? "issues" : undefined)}
      />
    </div>
  );
  const { data, error, refresh } = usePulls(server, 60_000);
  const signIn = useGitHubSignIn(server);
  const again = useAction(refresh);
  const offline = useLink(server).state === "offline";
  const failure = error ?? again.error;
  const ready = data?.access === "ready";
  if (tab === "issues") {
    return (
      <Page title={text.title}>
        {tabs}
        <IssueList server={server} projects={projects} signIn={signIn} onOpen={onIssue} />
        {signIn.terminal}
      </Page>
    );
  }
  return (
    <Page
      title={text.title}
      actions={
        ready && (
          <div className={css.actions}>
            <span>{text.readAt(when(data.read_at_ms))}</span>
            <Button busy={again.isPending} onClick={() => again.mutate(undefined)}>
              {text.refresh}
            </Button>
          </div>
        )
      }
    >
      {tabs}
      {failure?.code === "not_found" ? (
        <Lead title={text.access.outdatedTitle} body={text.access.outdatedBody} />
      ) : (
        failure && <FailureNotice failure={failure} />
      )}
      {!data && !error && (
        <p className={css.wait} role="status">
          {offline ? (
            text.offline
          ) : (
            <>
              <Spinner /> {text.loading}
            </>
          )}
        </p>
      )}
      {data && !ready && <Access server={server} access={data.access} signIn={signIn} />}
      {signIn.terminal}
      {ready && <Lists pulls={data} projects={projects} onOpen={onOpen} />}
    </Page>
  );
}

function Lists({
  pulls,
  projects,
  onOpen,
}: {
  pulls: Pulls;
  projects: Project[];
  onOpen: OpenPull;
}) {
  const groups = group(pulls);
  const count = groups.asked.length + groups.mine.length + groups.others.length;
  const hidden = pulls.repositories.filter(({ readable }) => !readable);
  const cut = pulls.repositories.filter(({ open, pulls }) => (open ?? 0) > pulls.length);
  const { verdict } = text;
  return (
    <>
      <Lead
        title={
          groups.asked.length > 0
            ? verdict.asked(groups.asked.length)
            : count > 0
              ? verdict.calm
              : verdict.none
        }
        body={verdict.body}
      />
      {(["asked", "mine", "others"] as const).map(
        (key) =>
          groups[key].length > 0 && (
            <Section key={key} title={text.groups[key]}>
              <PullRows
                list={groups[key]}
                projects={pulls.repositories.length > 1 ? projects : undefined}
                onOpen={onOpen}
              />
            </Section>
          ),
      )}
      {(hidden.length > 0 || cut.length > 0) && (
        <div className={css.notes}>
          {cut.map(({ name, open, pulls }) => (
            <p key={name}>{text.more(pulls.length, open ?? 0, name)}</p>
          ))}
          {hidden.length > 0 && (
            <p>
              {text.hidden(
                hidden.map(({ name }) => name),
                pulls.me ?? undefined,
              )}
            </p>
          )}
        </div>
      )}
    </>
  );
}

export function PullRows({
  list,
  projects,
  onOpen,
}: {
  list: Found[];
  /** Pour nommer le projet de chacune, quand il y en a plusieurs. */
  projects?: Project[];
  onOpen: OpenPull;
}) {
  const name = (project: string, repository: string) =>
    projects?.find(({ id }) => id === project)?.name ?? repository;
  return (
    <ul className={css.list}>
      {list.map(({ pull, project, repository }) => {
        const stand = standing(pull);
        const Icon = pull.state === "merged" ? GitMerge : GitPullRequest;
        return (
          <li key={pull.url}>
            <button type="button" onClick={() => onOpen(project, pull.number)}>
              <Icon size={17} aria-hidden="true" data-tone={toneOf(stand)} />
              <span className={css.what}>
                <strong>{pull.title}</strong>
                <small>
                  {text.by(
                    pull.number,
                    pull.author ?? text.gone,
                    pull.updated_at_ms == null ? undefined : ago(pull.updated_at_ms),
                    projects && name(project, repository),
                  )}
                </small>
              </span>
              <span className={css.state} data-tone={toneOf(stand)}>
                {text.standing[stand === "expected" && pull.asked ? "yours" : stand]}
              </span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
