import { ArrowLeft } from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";
import type { Schemas } from "@/lib/api";
import { ago } from "@/lib/format";
import { useApi, useLink } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, Empty, FailureNotice, Notice, Spinner } from "@/ui";
import css from "./config.module.css";
import { origin, type Context } from "./shared";

const text = t.config;

export function Instructions({
  server,
  files,
  ctx,
}: {
  server: string;
  files: Schemas["InstructionFile"][];
  ctx: Context;
}) {
  const [picked, setPicked] = useState<string>();
  const root = useRef<HTMLDivElement>(null);
  const returning = useRef<string>(undefined);
  // Sur un écran large, le premier fichier est ouvert d'office.
  const shown = files.find((file) => file.id === picked) ?? files[0];
  const narrowPick = files.some((file) => file.id === picked);

  // En étroit, un volet remplace l'autre : le focus suit, sans quoi il se perd.
  useEffect(() => {
    if (narrowPick) {
      const back = root.current?.querySelector<HTMLButtonElement>("[data-back] button");
      if (back && getComputedStyle(back.parentElement!).display !== "none") back.focus();
    } else if (returning.current) {
      root.current?.querySelector<HTMLButtonElement>(`[data-id="${returning.current}"]`)?.focus();
      returning.current = undefined;
    }
  }, [narrowPick]);

  if (!shown) return <Empty title={text.noInstructions}>{text.noInstructionsBody}</Empty>;
  return (
    <div ref={root} className={css.split} data-picked={narrowPick || undefined}>
      <ul className={css.files} aria-label={text.files}>
        {files.map((file) => (
          <li key={file.id}>
            <button
              type="button"
              data-id={file.id}
              aria-current={file.id === shown.id || undefined}
              onClick={() => setPicked(file.id)}
            >
              <strong>{file.name}</strong>
              <span>{origin(file, ctx)}</span>
            </button>
          </li>
        ))}
      </ul>
      <div className={css.viewer}>
        <div data-back className={css.back}>
          <Button
            onClick={() => {
              returning.current = shown.id;
              setPicked(undefined);
            }}
          >
            <ArrowLeft size={14} aria-hidden="true" />
            {text.backToList}
          </Button>
        </div>
        <Content key={shown.id} server={server} file={shown} ctx={ctx} />
      </div>
    </div>
  );
}

function Content({
  server,
  file,
  ctx,
}: {
  server: string;
  file: Schemas["InstructionFile"];
  ctx: Context;
}) {
  const content = useApi<Schemas["InstructionContent"]>(
    server,
    "config",
    `/v1/config/instructions/${encodeURIComponent(file.id)}`,
    { refetchInterval: 30_000 },
  );
  const offline = useLink(server).state === "offline";
  return (
    <>
      <header>
        <h2>{file.name}</h2>
        <p className={css.path} data-selectable>
          {ctx.short(file.path)}
        </p>
        {file.modified_at_ms != null && <p>{text.modified(ago(file.modified_at_ms))}</p>}
      </header>
      {content.error && !offline && <FailureNotice failure={content.error} />}
      {content.data ? (
        <>
          {content.data.truncated && (
            <Notice tone="warn" title={text.truncated}>
              {text.truncatedBody}
            </Notice>
          )}
          {content.data.content ? (
            <pre className={css.content} tabIndex={0} aria-label={text.content(file.name)}>
              {content.data.content}
            </pre>
          ) : (
            <p className={css.quiet}>{text.emptyFile}</p>
          )}
        </>
      ) : offline ? (
        <p className={css.quiet}>{text.offlineEmpty}</p>
      ) : (
        !content.error && <Spinner />
      )}
    </>
  );
}
