import { useEffect, useRef, useState } from "react";
import { useSessions } from "@/app/data";
import { labelOf } from "@/app/layout";
import { addDraft, dropDraft } from "@/features/chat/Composer";
import { Diff, Sums } from "@/features/chat/Diff";
import type { Schemas, Session } from "@/lib/api";
import { moment } from "@/lib/format";
import { useAction, useLink } from "@/lib/server";
import { t } from "@/lib/text";
import type { Failure } from "@/lib/transport";
import { Button, Dialog, FailureNotice, Notice, Spinner, swapDialog } from "@/ui";
import { claimFocus } from "@/ui/focus";
import { reread, restore, usePoint, usePoints, type Point, type PointDetail } from "./points";
import css from "./points.module.css";

const text = t.points;
/** Au-delà, les différences restent repliées. */
const FEW = 3;

type Step =
  | { at: "list" }
  | { at: "point"; id: string }
  | { at: "done"; files: number; undo: Point; draft: string }
  | { at: "undone"; files: number };

/** La liste des états gardés, ce qu'un retour changerait, puis ce qui vient d'être fait. */
export function PointsDialog({
  server,
  session,
  point,
  onClose: close,
}: {
  server: string;
  session: Session;
  /** Ouvrir directement sur cet état, choisi depuis sa demande. */
  point?: string;
  onClose: () => void;
}) {
  const [step, show] = useState<Step>(point ? { at: "point", id: point } : { at: "list" });
  const setStep = (next: Step) => {
    // Un retour annulé se dit dans la même fenêtre : aucune autre ne prend sa place.
    if (next.at !== "undone") swapDialog();
    show(next);
  };
  const list = usePoints(server, session.id, true);
  // Chaque étape est une fenêtre neuve : seule la première sait d'où l'on vient.
  const [origin] = useState(() => document.activeElement);
  const onClose = () => {
    close();
    if (origin instanceof HTMLElement) claimFocus(origin);
  };
  const body = useRef<HTMLDivElement>(null);
  // D'une étape à l'autre, le bouton touché disparaît : le focus reste dans la fenêtre.
  const first = useRef(true);
  useEffect(() => {
    if (first.current) first.current = false;
    else body.current?.focus();
  }, [step.at]);

  const chosen =
    step.at === "point" ? list.data?.items.find(({ id }) => id === step.id) : undefined;
  const title =
    step.at === "point"
      ? chosen?.kind === "restore"
        ? text.undoTitle
        : text.detailTitle
      : text.title;

  if (step.at === "point") {
    return (
      <Preview
        server={server}
        session={session}
        point={step.id}
        title={title}
        body={body}
        onList={() => setStep({ at: "list" })}
        onClose={onClose}
        onDone={setStep}
      />
    );
  }
  if (step.at === "done" || step.at === "undone") {
    return (
      <Done
        server={server}
        session={session}
        step={step}
        body={body}
        onStep={setStep}
        onClose={onClose}
      />
    );
  }

  const access = list.data?.access;
  return (
    <Dialog open wide onClose={onClose} title={title} footer={<Close onClose={onClose} />}>
      <div ref={body} tabIndex={-1} className={css.body}>
        <p className={css.quiet}>{text.intro}</p>
        {list.error && <Refused failure={list.error} />}
        {!list.data && !list.error && <Wait server={server}>{text.loading}</Wait>}
        {access && access !== "ready" && (
          <Notice tone="warn" title={text.access[access].title}>
            {text.access[access].body}
          </Notice>
        )}
        {list.data?.items.length === 0 && access === "ready" && <p>{text.empty}</p>}
        {list.data && list.data.items.length > 0 && (
          <ul className={css.points}>
            {list.data.items.map((item) => (
              <li key={item.id}>
                <button type="button" onClick={() => setStep({ at: "point", id: item.id })}>
                  <time dateTime={new Date(item.at_ms).toISOString()}>{moment(item.at_ms)}</time>
                  <span>{nameOf(item)}</span>
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
    </Dialog>
  );
}

const nameOf = (point: Point) =>
  point.kind === "restore" ? text.beforeRestore : (point.text ?? text.unnamed);

function Preview({
  server,
  session,
  point,
  title,
  body,
  onList,
  onClose,
  onDone,
}: {
  server: string;
  session: Session;
  point: string;
  title: string;
  body: React.RefObject<HTMLDivElement | null>;
  onList: () => void;
  onClose: () => void;
  onDone: (step: Step) => void;
}) {
  const { data, error } = usePoint(server, session.id, point);
  const run = useAction(() => restore(server, session.id, point));
  const confirm = () =>
    run.mutate(undefined, {
      onSuccess: ({ files, undo }) => {
        const names = data?.files.map((file) => file.path) ?? [];
        const draft = text.draft(names, data?.files_total ?? files);
        addDraft(session.id, draft);
        void reread(server);
        onDone({ at: "done", files, undo, draft });
      },
    });
  return (
    <Dialog
      open
      wide
      onClose={onClose}
      title={title}
      footer={
        <>
          <Button variant="plain" onClick={onList}>
            {text.back}
          </Button>
          <Button autoFocus onClick={onClose}>
            {t.common.cancel}
          </Button>
          {data && data.files_total > 0 && (
            <Button variant="primary" busy={run.isPending} onClick={confirm}>
              {run.error ? t.common.retry : text.confirm}
            </Button>
          )}
        </>
      }
    >
      <div ref={body} tabIndex={-1} className={css.body}>
        {run.error && <Refused failure={run.error} />}
        {error && <Refused failure={error} />}
        {!data && !error && <Wait server={server}>{text.reading}</Wait>}
        {data && <Changes server={server} detail={data} />}
      </div>
    </Dialog>
  );
}

function Changes({ server, detail }: { server: string; detail: PointDetail }) {
  const sessions = useSessions(server).data ?? [];
  const [open, setOpen] = useState<ReadonlySet<string>>(
    () => new Set(detail.files.length <= FEW ? detail.files.map((file) => file.path) : []),
  );
  const shared = detail.shared_with.map((id) => {
    const other = sessions.find((one) => one.id === id);
    return other ? labelOf(other) : text.otherSession;
  });
  return (
    <>
      <p className={css.asked}>
        <span>{moment(detail.at_ms)}</span>
        <strong>{text.quoted(nameOf(detail))}</strong>
      </p>
      <p>{text.conversation}</p>
      {shared.length > 0 && <p className={css.caution}>{text.shared(shared)}</p>}
      {detail.files_total === 0 ? (
        <p>{text.same}</p>
      ) : (
        <section className={css.changes} aria-label={text.changes(detail.files_total)}>
          <h3>{text.changes(detail.files_total)}</h3>
          <p className={css.quiet}>{text.signs}</p>
          <ul>
            {detail.files.map((file) => (
              <li key={file.path}>
                <details
                  open={open.has(file.path)}
                  onToggle={(event) => {
                    const shown = event.currentTarget.open;
                    setOpen((now) => {
                      if (now.has(file.path) === shown) return now;
                      const next = new Set(now);
                      if (!next.delete(file.path)) next.add(file.path);
                      return next;
                    });
                  }}
                >
                  <summary title={file.path}>
                    <code>{file.path}</code>
                    <Sums file={file} />
                  </summary>
                  {/* Un différentiel fermé n'est pas construit : il y en a parfois des centaines. */}
                  {open.has(file.path) && <Content file={file} />}
                </details>
              </li>
            ))}
          </ul>
          {detail.files.length < detail.files_total && (
            <p className={css.quiet}>{text.cut(detail.files.length, detail.files_total)}</p>
          )}
        </section>
      )}
      {detail.skipped.length > 0 && (
        <div>
          <p>{text.kept}</p>
          <ul className={css.kept}>
            {detail.skipped.map((path) => (
              <li key={path}>
                <code>{path}</code>
              </li>
            ))}
          </ul>
        </div>
      )}
      {detail.commits_since == null ? (
        <p className={css.quiet}>{text.commitsUnknown}</p>
      ) : (
        detail.commits_since > 0 && <p>{text.commits(detail.commits_since)}</p>
      )}
    </>
  );
}

function Content({ file }: { file: Schemas["FileChange"] }) {
  return file.patch ? <Diff file={file} bare /> : <p className={css.quiet}>{text.noPreview}</p>;
}

function Done({
  server,
  session,
  step,
  body,
  onStep,
  onClose,
}: {
  server: string;
  session: Session;
  step: Extract<Step, { at: "done" | "undone" }>;
  body: React.RefObject<HTMLDivElement | null>;
  onStep: (step: Step) => void;
  onClose: () => void;
}) {
  const undo = useAction((point: string) => restore(server, session.id, point));
  return (
    <Dialog
      open
      wide
      onClose={onClose}
      title={text.title}
      footer={
        <>
          {step.at === "done" && (
            <Button
              busy={undo.isPending}
              onClick={() =>
                undo.mutate(step.undo.id, {
                  onSuccess: ({ files }) => {
                    // Le message préparé dirait désormais le contraire de ce qui est vrai.
                    dropDraft(session.id, step.draft);
                    void reread(server);
                    onStep({ at: "undone", files });
                  },
                })
              }
            >
              {text.undo}
            </Button>
          )}
          <Button variant="primary" onClick={onClose}>
            {t.common.close}
          </Button>
        </>
      }
    >
      <div ref={body} tabIndex={-1} className={css.body}>
        {undo.error && <Refused failure={undo.error} />}
        <div role="status" className={css.body}>
          <p>{step.at === "done" ? text.done(step.files) : text.undone(step.files)}</p>
          {step.at === "done" && <p className={css.quiet}>{text.drafted}</p>}
        </div>
      </div>
    </Dialog>
  );
}

function Refused({ failure }: { failure: Failure }) {
  if (failure.code === "session_busy") {
    return (
      <Notice tone="danger" title={text.busy.title}>
        {text.busy.body}
      </Notice>
    );
  }
  if (failure.code === "not_a_git_repository") {
    return (
      <Notice tone="danger" title={text.noRepositoryTitle}>
        {text.access.no_repository.body}
      </Notice>
    );
  }
  return <FailureNotice failure={failure} />;
}

function Close({ onClose }: { onClose: () => void }) {
  return (
    <Button autoFocus onClick={onClose}>
      {t.common.close}
    </Button>
  );
}

/** Hors ligne, rien ne se lit : un témoin qui tourne mentirait. */
function Wait({ server, children }: { server: string; children: string }) {
  const offline = useLink(server).state === "offline";
  return (
    <p className={css.wait} role="status">
      {offline ? (
        text.offline
      ) : (
        <>
          <Spinner /> {children}
        </>
      )}
    </p>
  );
}
