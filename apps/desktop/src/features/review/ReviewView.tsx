import { ArrowClockwise, CaretLeft } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";
import { useId, useState } from "react";
import { isActive, labelOf } from "@/app/layout";
import { Page, Section } from "@/app/Page";
import { addDraft } from "@/features/chat/Composer";
import { Diff, Sums } from "@/features/chat/Diff";
import { Kind } from "@/features/projects/git";
import type { Project, Schemas, Session } from "@/lib/api";
import { api, useAction } from "@/lib/server";
import { t } from "@/lib/text";
import type { Failure } from "@/lib/transport";
import { Button, Empty, FailureNotice, IconButton, Notice, Spinner, Technical } from "@/ui";
import css from "./review.module.css";

const text = t.review;
type Changes = Schemas["Changes"];
type UnsavedFile = Schemas["UnsavedFile"];
/** Peu de fichiers : autant les lire tout de suite. */
const FEW = 3;

/** Les modifications pas encore enregistrées d'un projet ou d'une copie, à relire puis à enregistrer. */
export function ReviewView({
  server,
  project,
  folder,
  session,
  onBack,
  onAsk,
}: {
  server: string;
  project: Project;
  /** Copie de travail, si ce n'est pas le dossier du projet. */
  folder: string | undefined;
  /** Session d'où l'on vient : c'est à elle qu'une correction se demande. */
  session: Session | undefined;
  onBack: () => void;
  /** Montre la conversation de la session, un brouillon prêt. */
  onAsk: (session: string) => void;
}) {
  const place = folder ? `?folder=${encodeURIComponent(folder)}` : "";
  const path = `/v1/projects/${project.id}`;
  // Hors du cache commun : un fichier ne doit pas changer sous les yeux de qui le lit.
  const read = useQuery<Changes, Failure>({
    queryKey: ["review", server, project.id, folder],
    queryFn: () => api<Changes>(server, "GET", `${path}/changes${place}`),
    refetchOnMount: "always",
    gcTime: 0,
  });
  const [saved, setSaved] = useState<Schemas["Commit"]>();
  // Gardé ici : une nouvelle lecture n'efface pas ce qui est écrit.
  const [message, setMessage] = useState("");
  const changes = read.data;
  const ask = (draft: string) => {
    if (!session) return;
    addDraft(session.id, draft);
    onAsk(session.id);
  };
  return (
    <Page
      title={text.title}
      above={
        <Button variant="plain" onClick={onBack}>
          <CaretLeft size={13} aria-hidden="true" />
          {text.backTo(session ? labelOf(session) : project.name)}
        </Button>
      }
      actions={
        <IconButton
          label={text.again}
          busy={read.isFetching && !read.isPending}
          onClick={() => void read.refetch()}
        >
          <ArrowClockwise size={16} />
        </IconButton>
      }
    >
      {changes && (
        <p className={css.where}>
          {changes.branch ? (
            <>
              {text.where(project.name)} <code>{changes.branch}</code>
            </>
          ) : (
            text.detached(project.name)
          )}
        </p>
      )}
      {saved && (
        <Notice title={text.saved(saved.short_hash)}>
          <p>{saved.subject}</p>
        </Notice>
      )}
      {session && isActive(session) && <Notice title={text.working}>{text.workingBody}</Notice>}
      {read.error && <FailureNotice failure={read.error} />}
      {read.isPending && (
        <p className={css.wait} role="status">
          <Spinner /> {text.loading}
        </p>
      )}
      {changes?.files.length === 0 && (
        <Empty title={text.clean} action={<Button onClick={onBack}>{t.common.back}</Button>}>
          {text.cleanBody}
        </Empty>
      )}
      {changes && changes.files.length > 0 && (
        <Reading
          // Une nouvelle lecture repart de tous ses fichiers.
          key={read.dataUpdatedAt}
          changes={changes}
          message={message}
          onMessage={setMessage}
          onSave={(message, files) =>
            api<Schemas["Commit"]>(server, "POST", `${path}/commit${place}`, {
              message,
              head: changes.head ?? null,
              files: files.map((file) => ({ path: file.path, stamp: file.stamp })),
            } satisfies Schemas["CommitChanges"])
          }
          onSaved={(commit) => {
            setSaved(commit);
            void read.refetch();
          }}
          onAgain={() => void read.refetch()}
          onAsk={session && ask}
        />
      )}
    </Page>
  );
}

function Reading({
  changes,
  message,
  onMessage,
  onSave,
  onSaved,
  onAgain,
  onAsk,
}: {
  changes: Changes;
  message: string;
  onMessage: (message: string) => void;
  onSave: (message: string, files: UnsavedFile[]) => Promise<Schemas["Commit"]>;
  onSaved: (commit: Schemas["Commit"]) => void;
  onAgain: () => void;
  onAsk: ((draft: string) => void) | undefined;
}) {
  const { files } = changes;
  const id = useId();
  const [left, setLeft] = useState<ReadonlySet<string>>(new Set());
  const [open, setOpen] = useState<ReadonlySet<string>>(
    () => new Set(files.length <= FEW ? files.map((file) => file.path) : []),
  );
  const chosen = files.filter((file) => !left.has(file.path));
  const save = useAction(() => onSave(message, chosen));
  const ready = message.trim() !== "" && chosen.length > 0 && !save.isPending;
  const submit = () =>
    save.mutate(undefined, {
      onSuccess: (commit) => {
        onMessage("");
        onSaved(commit);
      },
    });
  const unfolded = files.every((file) => open.has(file.path));
  return (
    <>
      {changes.unfinished && (
        <Notice tone="warn" title={text.unfinished}>
          {text.unfinishedBody}
        </Notice>
      )}
      <Section
        title={text.chosen(chosen.length, files.length)}
        actions={
          <Button
            variant="plain"
            onClick={() => setOpen(new Set(unfolded ? [] : files.map((file) => file.path)))}
          >
            {unfolded ? text.fold : text.unfold}
          </Button>
        }
      >
        <ul className={css.files} data-plain={changes.unfinished || undefined}>
          {!changes.unfinished && files.length > 1 && (
            <li className={css.all}>
              <label>
                <input
                  type="checkbox"
                  checked={chosen.length > 0}
                  ref={(box) => {
                    if (box) box.indeterminate = left.size > 0 && chosen.length > 0;
                  }}
                  onChange={() =>
                    setLeft(new Set(left.size > 0 ? [] : files.map((file) => file.path)))
                  }
                />
                {text.all}
              </label>
            </li>
          )}
          {files.map((file) => (
            <li key={file.path} data-left={left.has(file.path) || undefined}>
              {!changes.unfinished && (
                <input
                  type="checkbox"
                  aria-label={text.choose(file.path)}
                  checked={!left.has(file.path)}
                  onChange={() => setLeft(toggled(left, file.path))}
                />
              )}
              <details
                open={open.has(file.path)}
                onToggle={(event) => {
                  if (event.currentTarget.open !== open.has(file.path)) {
                    setOpen(toggled(open, file.path));
                  }
                }}
              >
                <summary title={file.path}>
                  <Kind of={file.change} />
                  <code>{file.path}</code>
                  <Sums file={file} />
                </summary>
                {/* Un différentiel fermé n'est pas construit : il y en a parfois des centaines. */}
                {open.has(file.path) && <Content file={file} onAsk={onAsk} />}
              </details>
            </li>
          ))}
        </ul>
        {changes.truncated && <p className={css.quiet}>{text.cut}</p>}
      </Section>
      {!changes.unfinished && (
        <form
          className={css.save}
          onSubmit={(event) => {
            event.preventDefault();
            if (ready) submit();
          }}
        >
          {save.error && (
            <Refused
              failure={save.error}
              onAgain={onAgain}
              onAsk={
                onAsk && save.error.detail
                  ? () => onAsk(text.refusedDraft(save.error?.detail ?? ""))
                  : undefined
              }
            />
          )}
          <label htmlFor={id}>{text.message}</label>
          <textarea
            id={id}
            rows={2}
            value={message}
            placeholder={text.example}
            onChange={(event) => onMessage(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && (event.metaKey || event.ctrlKey) && ready) submit();
            }}
          />
          <div>
            <p className={css.quiet}>{text.local}</p>
            <Button type="submit" variant="primary" busy={save.isPending} disabled={!ready}>
              {text.save(chosen.length)}
            </Button>
          </div>
        </form>
      )}
    </>
  );
}

function toggled(set: ReadonlySet<string>, item: string): ReadonlySet<string> {
  const next = new Set(set);
  if (!next.delete(item)) next.add(item);
  return next;
}

function Content({
  file,
  onAsk,
}: {
  file: UnsavedFile;
  onAsk: ((draft: string) => void) | undefined;
}) {
  return (
    <>
      {file.from && <p className={css.quiet}>{text.from(file.from)}</p>}
      {file.patch ? (
        <Diff file={file} bare />
      ) : (
        <p className={css.quiet}>{file.truncated ? text.tooBig : text.noPreview}</p>
      )}
      {onAsk && (
        <Button variant="plain" className={css.fix} onClick={() => onAsk(text.fixDraft(file.path))}>
          {text.fix}
        </Button>
      )}
    </>
  );
}

function Refused({
  failure,
  onAgain,
  onAsk,
}: {
  failure: Failure;
  onAgain: () => void;
  onAsk: (() => void) | undefined;
}) {
  if (failure.code === "changes_moved") {
    return (
      <FailureNotice failure={failure} action={<Button onClick={onAgain}>{text.again}</Button>} />
    );
  }
  if (failure.code !== "commit_refused") return <FailureNotice failure={failure} />;
  // Ce que disent les contrôles du projet est la raison du refus : à lire, pas à déplier.
  const { what, fix } = t.failure(failure.code);
  return (
    <Notice
      tone="danger"
      title={what}
      action={onAsk && <Button onClick={onAsk}>{text.askFix}</Button>}
    >
      <p>{fix}</p>
      {failure.detail && <Technical>{failure.detail}</Technical>}
    </Notice>
  );
}
