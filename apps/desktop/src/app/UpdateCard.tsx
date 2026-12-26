import { useState } from "react";
import { announced, type Release } from "@/features/news/notes";
import { percent } from "@/lib/format";
import { t } from "@/lib/text";
import { Button } from "@/ui";
import css from "./update.module.css";
import type { useAppUpdate } from "./updates";

const text = t.shell.update;

/** Nouvelle version de l'app : une petite fenêtre, à la place où le Mac pose ses notifications. */
export function UpdateCard({
  app,
  onNotes,
}: {
  app: ReturnType<typeof useAppUpdate>;
  onNotes: (release: Release) => void;
}) {
  const [hidden, setHidden] = useState<string>();
  const { auto, installed, install, progress, relaunch } = app;
  const next = app.check.data;
  if (!next) return null;
  const { isPending } = install;
  // En automatique, il n'y a rien à dire avant que la nouvelle version soit prête.
  if (auto && !installed && !install.variables?.relaunch) return null;
  const step = `${next.version} ${installed}`;
  if (hidden === step) return null;
  const error = install.error ?? relaunch.error;
  const failure = error && t.failure(error.code);
  const notes = announced(next.notes, next.version);
  const later = (
    <Button variant="plain" onClick={() => setHidden(step)}>
      {t.common.later}
    </Button>
  );
  return (
    <aside className={css.card} role="status" aria-label={text.available}>
      <strong>{failure ? failure.what : installed ? text.ready : text.available}</strong>
      <p>
        {failure
          ? failure.fix
          : installed
            ? text.readyBody(next.version)
            : text.version(next.version)}
      </p>
      {notes && !failure && !isPending && (
        <Button variant="plain" className={css.notes} onClick={() => onNotes(notes)}>
          {t.news.preview}
        </Button>
      )}
      {isPending ? (
        <div className={css.progress}>
          <span
            role="progressbar"
            aria-label={text.installing}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={progress === null ? undefined : Math.round(progress * 100)}
          >
            <i style={{ scale: `${progress ?? 0} 1` }} />
          </span>
          <small>{progress === null ? text.installing : percent(progress * 100)}</small>
        </div>
      ) : (
        <footer>
          {later}
          {installed ? (
            <Button variant="primary" busy={relaunch.isPending} onClick={() => relaunch.mutate()}>
              {text.relaunch}
            </Button>
          ) : (
            <Button variant="primary" onClick={() => install.mutate({ relaunch: true })}>
              {failure ? t.common.retry : text.install}
            </Button>
          )}
        </footer>
      )}
    </aside>
  );
}
