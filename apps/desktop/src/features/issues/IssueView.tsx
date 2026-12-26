import { ArrowSquareOut, CaretLeft } from "@phosphor-icons/react";
import { useState } from "react";
import { useSessions } from "@/app/data";
import { Page, Section } from "@/app/Page";
import { Markdown } from "@/features/chat/MarkdownView";
import { readable } from "@/features/pulls/pulls";
import css from "@/features/pulls/pulls.module.css";
import type { Project, Session } from "@/lib/api";
import { when } from "@/lib/format";
import { useLink } from "@/lib/server";
import { t } from "@/lib/text";
import { transport } from "@/lib/transport";
import { Button, FailureNotice, Spinner } from "@/ui";
import { useIssue, useIssues, type IssueDetail } from "./issues";
import { StartDialog } from "./StartDialog";

const text = t.issues;

interface Props {
  server: string;
  project: Project;
  number: number;
  onPull: (number: number) => void;
  onSession: (id: string) => void;
  onStarted: (session: Session) => void;
}

/** Un ticket : ce qu'il demande, ce qui s'en dit, et à qui le confier. */
export function IssueView({ onBack, ...props }: Props & { onBack: () => void }) {
  const { server, project, number } = props;
  const { data: issue, error } = useIssue(server, project.id, number);
  const known = useIssues(server).data?.repositories.find(({ projects }) =>
    projects.includes(project.id),
  );
  const offline = useLink(server).state === "offline";
  const title = issue?.title ?? known?.issues.find((one) => one.number === number)?.title;
  return (
    <Page
      title={title ?? `#${number}`}
      long
      above={
        <Button variant="plain" onClick={onBack}>
          <CaretLeft size={13} aria-hidden="true" />
          {text.all}
        </Button>
      }
    >
      {error && <FailureNotice failure={error} />}
      {!issue && !error && (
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
      {issue && <Detail issue={issue} {...props} />}
    </Page>
  );
}

function Detail({
  issue,
  server,
  project,
  onPull,
  onSession,
  onStarted,
}: Props & { issue: IssueDetail }) {
  const [giving, setGiving] = useState(false);
  const sessions = useSessions(server).data;
  const session = sessions?.find(({ id }) => id === issue.session_id);
  const body = readable(issue.body);
  return (
    <>
      <div className={css.intro}>
        <p>{text.author(issue.author ?? text.gone)}</p>
        <p>
          {text.opened(
            issue.number,
            project.name,
            issue.created_at_ms == null ? undefined : when(issue.created_at_ms),
          )}
          <Button
            variant="plain"
            onClick={() => void transport().then((app) => app.openUrl(issue.url))}
          >
            {text.github}
            <ArrowSquareOut size={14} aria-hidden="true" />
          </Button>
        </p>
        {issue.labels.length > 0 && <p>{text.labels(issue.labels.map(({ name }) => name))}</p>}
        {issue.assignees.length > 0 && <p>{text.assignees(issue.assignees)}</p>}
      </div>
      <div className={css.choices}>
        {session ? (
          <Button variant="primary" onClick={() => onSession(session.id)}>
            {text.openSession}
          </Button>
        ) : issue.open ? (
          <Button variant="primary" onClick={() => setGiving(true)}>
            {text.give}
          </Button>
        ) : (
          <p className={css.quiet}>{text.closed}</p>
        )}
        {issue.pulls.map((number) => (
          <Button key={number} onClick={() => onPull(number)}>
            {text.pull(number)}
          </Button>
        ))}
      </div>
      {giving && (
        <StartDialog
          server={server}
          project={project.id}
          number={issue.number}
          session={session}
          onStarted={onStarted}
          onSession={onSession}
          onClose={() => setGiving(false)}
        />
      )}
      <Section title={text.description}>
        {body ? <Markdown>{body}</Markdown> : <p className={css.quiet}>{text.noDescription}</p>}
      </Section>
      {issue.comments_list.length > 0 && (
        <Section title={text.discussion}>
          {issue.discussion_truncated && <p className={css.quiet}>{text.cut}</p>}
          <ul className={css.talk}>
            {issue.comments_list.map((comment, index) => (
              <li key={index}>
                <article>
                  <header>
                    <strong>{comment.author ?? text.gone}</strong>
                    {comment.at_ms != null && <small>{when(comment.at_ms)}</small>}
                  </header>
                  <Markdown>{readable(comment.body)}</Markdown>
                </article>
              </li>
            ))}
          </ul>
        </Section>
      )}
    </>
  );
}
