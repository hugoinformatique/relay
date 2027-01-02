import { CheckCircle, CircleDashed, WarningCircle } from "@phosphor-icons/react";
import { ArrowSquareOut, CaretLeft } from "@/ui/directed";
import { useState, type ReactNode } from "react";
import { chats } from "@/app/layout";
import { useChoices, type Launch } from "@/app/NewSession";
import { Page, Section } from "@/app/Page";
import { Diff, Sums } from "@/features/chat/Diff";
import { Markdown } from "@/features/chat/MarkdownView";
import { KindIcon } from "@/features/tools/icons";
import type { Project, PullDetail } from "@/lib/api";
import { when } from "@/lib/format";
import { t } from "@/lib/text";
import { transport } from "@/lib/transport";
import { Button, Disclosure, FailureNotice, Menu, MenuItem, Spinner } from "@/ui";
import { MergeDialog, OpinionDialog } from "./Decide";
import {
  approved,
  discussion,
  mergeable,
  readable,
  usePull,
  usePulls,
  type Remark,
  type Tone,
} from "./pulls";
import css from "./pulls.module.css";

const text = t.pulls;

/** Une pull request : où elle en est, ce qu'elle change, ce qui s'en dit, et quoi faire. */
export function PullView({
  server,
  project,
  number,
  onBack,
  onLaunch,
}: {
  server: string;
  project: Project;
  number: number;
  onBack: () => void;
  onLaunch: (launch: Launch) => void;
}) {
  const { data: pull, error } = usePull(server, project.id, number);
  const known = usePulls(server).data?.repositories.find(({ projects }) =>
    projects.includes(project.id),
  );
  const title = pull?.title ?? known?.pulls.find((one) => one.number === number)?.title;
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
      {!pull && !error && (
        <p className={css.wait} role="status">
          <Spinner /> {text.loading}
        </p>
      )}
      {pull && <Detail server={server} project={project} pull={pull} onLaunch={onLaunch} />}
    </Page>
  );
}

function Detail({
  server,
  project,
  pull,
  onLaunch,
}: {
  server: string;
  project: Project;
  pull: PullDetail;
  onLaunch: (launch: Launch) => void;
}) {
  const [asking, setAsking] = useState<"opinion" | "merge">();
  const open = pull.state === "open";
  const canMerge = mergeable(pull);
  // La relecture demandée passe avant la fusion : une seule action en avant.
  const first = canMerge && !(pull.asked && !pull.reviewed) ? "merge" : "opinion";
  const talk = discussion(pull);
  const body = readable(pull.body);
  return (
    <>
      <div className={css.intro}>
        <p>
          {text.propose(pull.author ?? text.gone, pull.commits ?? undefined)}{" "}
          <code>{pull.branch}</code> {text.towards} <code>{pull.base}</code>
        </p>
        <p>
          {text.opened(
            pull.number,
            project.name,
            pull.created_at_ms == null ? undefined : when(pull.created_at_ms),
          )}
          <Button
            variant="plain"
            onClick={() => void transport().then((app) => app.openUrl(pull.url))}
          >
            {text.github}
            <ArrowSquareOut size={14} aria-hidden="true" />
          </Button>
        </p>
      </div>
      <div className={css.stand}>
        <Checks pull={pull} />
        <Reviews pull={pull} />
        <Merging pull={pull} />
        {open && (
          <div className={css.act}>
            {canMerge && (
              <Button
                variant={first === "merge" ? "primary" : "quiet"}
                onClick={() => setAsking("merge")}
              >
                {text.merge.open}
              </Button>
            )}
            <Button
              variant={first === "opinion" && !pull.mine ? "primary" : "quiet"}
              onClick={() => setAsking("opinion")}
            >
              {text.opinion.open}
            </Button>
            <Helper server={server} project={project} pull={pull} onLaunch={onLaunch} />
          </div>
        )}
      </div>
      <OpinionDialog
        server={server}
        project={project.id}
        pull={pull}
        open={asking === "opinion"}
        onClose={() => setAsking(undefined)}
      />
      <MergeDialog
        server={server}
        project={project.id}
        pull={pull}
        open={asking === "merge"}
        onClose={() => setAsking(undefined)}
      />
      <Section title={text.description}>
        {body ? <Markdown>{body}</Markdown> : <p className={css.quiet}>{text.noDescription}</p>}
      </Section>
      <Section title={text.files(pull.changed_files)}>
        <ul className={css.files}>
          {pull.files.map((file) => (
            <li key={file.path}>
              <details open={pull.files.length <= 3 && file.patch !== ""}>
                <summary>
                  <code>{file.path}</code>
                  <Sums file={file} />
                </summary>
                {file.patch ? (
                  <Diff file={file} bare />
                ) : (
                  <p className={css.quiet}>{text.noPatch}</p>
                )}
              </details>
            </li>
          ))}
        </ul>
        {pull.files_truncated && (
          <p className={css.quiet}>{text.filesCut(pull.files.length, pull.changed_files)}</p>
        )}
      </Section>
      {talk.open.length + talk.settled.length > 0 && (
        <Section title={text.discussion}>
          {pull.discussion_truncated && <p className={css.quiet}>{text.discussionCut}</p>}
          <Remarks list={talk.open} />
          {talk.settled.length > 0 && (
            <Disclosure label={text.settled(talk.settled.length)}>
              <Remarks list={talk.settled} />
            </Disclosure>
          )}
        </Section>
      )}
    </>
  );
}

function Line({ tone, label, children }: { tone: Tone; label: string; children: ReactNode }) {
  const Icon = tone === "warn" ? WarningCircle : tone === "ok" ? CheckCircle : CircleDashed;
  return (
    <div className={css.line} data-tone={tone}>
      <Icon size={19} weight={tone ? "fill" : "regular"} aria-hidden="true" />
      <div>
        <span className="visually-hidden">{label}</span>
        {children}
      </div>
    </div>
  );
}

function Checks({ pull }: { pull: PullDetail }) {
  const labels = text.checks;
  const list = pull.checks_list.filter(({ state }) => state !== "skipped");
  const count = (state: string) => list.filter((check) => check.state === state).length;
  const hidden = pull.checks_total - pull.checks_list.length;
  const total = list.length + hidden;
  const order = { failed: 0, running: 1, passed: 2, skipped: 3 };
  const sorted = [...pull.checks_list].sort((a, b) => order[a.state] - order[b.state]);
  return (
    <Line
      label={labels.label}
      tone={pull.checks === "failed" ? "warn" : pull.checks === "passed" ? "ok" : undefined}
    >
      <p>
        {pull.checks === "failed"
          ? labels.failed(count("failed"), total)
          : pull.checks === "running"
            ? labels.running(count("running"), total)
            : pull.checks === "passed"
              ? labels.passed(total)
              : labels.none}
      </p>
      {sorted.length > 0 && (
        <Disclosure label={labels.detail}>
          <ul className={css.checks}>
            {sorted.map((check, index) => (
              <li key={`${check.name} ${index}`}>
                <span>{check.name}</span>
                <small data-tone={check.state === "failed" ? "warn" : undefined}>
                  {labels.states[check.state]}
                  {check.required && `${t.format.comma}${labels.required}`}
                </small>
                {check.url && (
                  <Button
                    variant="plain"
                    size="square"
                    aria-label={t.format.labelled(text.github, check.name)}
                    onClick={() => void transport().then((app) => app.openUrl(check.url ?? ""))}
                  >
                    <ArrowSquareOut size={14} aria-hidden="true" />
                  </Button>
                )}
              </li>
            ))}
          </ul>
          {hidden > 0 && <p className={css.quiet}>{labels.more(hidden)}</p>}
        </Disclosure>
      )}
    </Line>
  );
}

function Reviews({ pull }: { pull: PullDetail }) {
  const labels = text.reviews;
  const who = (verdict: string, outdated?: boolean) =>
    pull.opinions
      .filter((one) => one.verdict === verdict && (outdated ?? one.outdated) === one.outdated)
      .map(({ author }) => author ?? text.gone);
  const against = who("request_changes");
  const agree = who("approve", false);
  const older = who("approve", true);
  const silent = against.length + agree.length + older.length + pull.waiting_for.length === 0;
  return (
    <Line
      label={labels.label}
      tone={against.length > 0 ? "warn" : approved(pull) ? "ok" : undefined}
    >
      {against.length > 0 && <p>{labels.changes(against)}</p>}
      {agree.length > 0 && <p>{labels.approved(agree)}</p>}
      {older.length > 0 && (
        <p>
          {labels.approved(older)}
          {t.format.comma}
          {labels.older}
        </p>
      )}
      {pull.waiting_for.length > 0 && <p>{labels.waiting(pull.waiting_for)}</p>}
      {silent && <p>{pull.decision === "required" ? labels.required : labels.none}</p>}
    </Line>
  );
}

function Merging({ pull }: { pull: PullDetail }) {
  const labels = text.merging;
  const { base, merge } = pull;
  if (pull.state !== "open") {
    return (
      <Line label={labels.label} tone={pull.state === "merged" ? "ok" : undefined}>
        <p>{pull.state === "merged" ? labels.merged(base) : labels.closed}</p>
      </Line>
    );
  }
  const said = {
    ready: labels.ready(base),
    unstable: labels.ready(base),
    blocked: labels.blocked,
    behind: labels.behind(base),
    conflict: labels.conflict(base),
    draft: labels.draft,
    unknown: labels.unknown,
  }[merge];
  const tone =
    merge === "conflict" ? "warn" : merge === "ready" || merge === "unstable" ? "ok" : undefined;
  return (
    <Line label={labels.label} tone={pull.merge_pending ? undefined : tone}>
      <p>{pull.merge_pending ? labels.pending : said}</p>
      {!pull.can_merge && <p className={css.quiet}>{labels.noRight}</p>}
    </Line>
  );
}

/** Ouvre une session avec une demande déjà écrite, à relire avant de l'envoyer. */
function Helper({
  server,
  project,
  pull,
  onLaunch,
}: {
  server: string;
  project: Project;
  pull: PullDetail;
  onLaunch: (launch: Launch) => void;
}) {
  const choices = useChoices(server).filter(({ kind, ready }) => ready && chats(kind));
  const stuck =
    pull.mine &&
    (pull.conflict === true ||
      pull.checks === "failed" ||
      pull.opinions.some(({ verdict }) => verdict === "request_changes"));
  const label = stuck ? text.ai.fix : text.ai.review;
  const draft = stuck
    ? text.ai.fixDraft(pull.number, pull.repository, pull.branch)
    : text.ai.reviewDraft(pull.number, pull.repository);
  if (choices.length === 0) return null;
  return (
    <Menu trigger={<Button>{label}</Button>}>
      {choices.map((choice) => (
        <MenuItem
          key={choice.key}
          icon={<KindIcon of={choice} />}
          onSelect={() =>
            onLaunch({
              kind: choice.kind,
              account: choice.account,
              cwd: project.path,
              mode: "chat",
              draft,
            })
          }
        >
          {text.ai.with(choice.name)}
        </MenuItem>
      ))}
    </Menu>
  );
}

function Remarks({ list }: { list: Remark[] }) {
  if (list.length === 0) return null;
  return (
    <ul className={css.talk}>
      {list.map((remark, index) => (
        <li key={index}>
          {remark.kind === "thread" ? (
            <>
              <p className={css.place}>
                <code>{remark.path}</code>
                {remark.line ? `${t.format.comma}${text.line(remark.line)}` : ""}
                {remark.outdated && `${t.format.comma}${text.outdated}`}
              </p>
              {remark.comments.map((comment, at) => (
                <Said key={at} {...comment} />
              ))}
            </>
          ) : (
            <Said {...remark} />
          )}
        </li>
      ))}
    </ul>
  );
}

function Said({
  author,
  at_ms,
  body,
  verdict,
}: {
  author?: string | null;
  at_ms?: number | null;
  body: string;
  verdict?: keyof typeof text.said;
}) {
  return (
    <article>
      <header>
        <strong>{author ?? text.gone}</strong>
        {verdict && verdict !== "comment" && <span>{text.said[verdict]}</span>}
        {at_ms != null && <small>{when(at_ms)}</small>}
      </header>
      <Markdown>{readable(body)}</Markdown>
    </article>
  );
}
