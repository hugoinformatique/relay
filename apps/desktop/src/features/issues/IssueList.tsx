import { CircleDashed } from "@phosphor-icons/react";
import { useSessions } from "@/app/data";
import { Section } from "@/app/Page";
import { Access, Lead, type GitHubSignIn } from "@/features/pulls/Access";
import css from "@/features/pulls/pulls.module.css";
import type { Project } from "@/lib/api";
import { ago, when } from "@/lib/format";
import { useAction, useLink } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, FailureNotice, Spinner } from "@/ui";
import { group, useIssues, type Issues, type Ticket } from "./issues";

const text = t.issues;

export type OpenIssue = (project: string, number: number) => void;

/** Ce qui attend d'être fait, ce qui vous est confié d'abord. */
export function IssueList({
  server,
  projects,
  signIn,
  onOpen,
}: {
  server: string;
  projects: Project[];
  signIn: GitHubSignIn;
  onOpen: OpenIssue;
}) {
  const { data, error, refresh } = useIssues(server);
  const again = useAction(refresh);
  const offline = useLink(server).state === "offline";
  const failure = error ?? again.error;
  return (
    <>
      {failure?.code === "not_found" ? (
        <Lead title={t.pulls.access.outdatedTitle} body={t.pulls.access.outdatedBody} />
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
      {data && data.access !== "ready" && (
        <Access
          server={server}
          access={data.access}
          signIn={signIn}
          none={{ title: text.noneTitle, body: text.noneBody }}
        />
      )}
      {data?.access === "ready" && (
        <>
          <Lists server={server} data={data} projects={projects} onOpen={onOpen} />
          <div className={css.actions}>
            <span>{t.pulls.readAt(when(data.read_at_ms))}</span>
            <Button busy={again.isPending} onClick={() => again.mutate(undefined)}>
              {t.pulls.refresh}
            </Button>
          </div>
        </>
      )}
    </>
  );
}

function Lists({
  server,
  data,
  projects,
  onOpen,
}: {
  server: string;
  data: Issues;
  projects: Project[];
  onOpen: OpenIssue;
}) {
  const sessions = useSessions(server).data;
  const groups = group(data);
  const count = groups.mine.length + groups.others.length;
  const hidden = data.repositories.filter(({ readable }) => !readable);
  const cut = data.repositories.filter(({ open, issues }) => (open ?? 0) > issues.length);
  const several = data.repositories.length > 1;
  // Une session terminée ne s'occupe plus de rien, même si la liste date d'avant.
  const taken = (id: string | null | undefined) =>
    Boolean(id) && (sessions === undefined || sessions.some((session) => session.id === id));
  const row = ({ issue, project, repository }: Ticket) => (
    <li key={issue.url}>
      <button type="button" onClick={() => onOpen(project, issue.number)}>
        <CircleDashed size={17} aria-hidden="true" />
        <span className={css.what}>
          <strong>{issue.title}</strong>
          <small>
            {text.by(
              issue.number,
              issue.author ?? text.gone,
              issue.updated_at_ms == null ? undefined : ago(issue.updated_at_ms),
              several ? (projects.find(({ id }) => id === project)?.name ?? repository) : undefined,
            )}
          </small>
        </span>
        <span className={css.state}>
          {taken(issue.session_id)
            ? text.taken
            : issue.pulls[0] !== undefined && text.proposed(issue.pulls[0])}
        </span>
      </button>
    </li>
  );
  return (
    <>
      <Lead
        title={
          groups.mine.length > 0
            ? text.verdict.mine(groups.mine.length)
            : count > 0
              ? text.verdict.open(count)
              : text.verdict.none
        }
        body={text.verdict.body}
      />
      {groups.mine.length === 0 && count > 0 && (
        <ul className={css.list}>{groups.others.map(row)}</ul>
      )}
      {(["mine", "others"] as const).map(
        (key) =>
          groups.mine.length > 0 &&
          groups[key].length > 0 && (
            <Section key={key} title={text.groups[key]}>
              <ul className={css.list}>{groups[key].map(row)}</ul>
            </Section>
          ),
      )}
      {(hidden.length > 0 || cut.length > 0) && (
        <div className={css.notes}>
          {cut.map(({ name, open, issues }) => (
            <p key={name}>{text.more(issues.length, open ?? 0, name)}</p>
          ))}
          {hidden.length > 0 && <p>{text.hidden(hidden.map(({ name }) => name))}</p>}
        </div>
      )}
    </>
  );
}
