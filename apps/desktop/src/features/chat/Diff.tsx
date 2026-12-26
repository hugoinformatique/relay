import { useMemo } from "react";
import type { Schemas } from "@/lib/api";
import { t } from "@/lib/text";
import css from "./chat.module.css";

type FileChange = Schemas["FileChange"];

interface Line {
  sign: " " | "+" | "-" | "@";
  text: string;
  number: number | undefined;
}

/** Lignes d'un différentiel unifié, numérotées comme dans le fichier après modification. */
export function lines(patch: string): Line[] {
  let next = 1;
  return patch
    .replace(/\n$/, "")
    .split("\n")
    .flatMap((line): Line[] => {
      const start = /^@@ -\d+(?:,\d+)? \+(\d+)/.exec(line);
      if (start) {
        next = Number(start[1]);
        return [{ sign: "@", text: "", number: undefined }];
      }
      if (line.startsWith("\\")) return [];
      const sign = line.startsWith("+") ? "+" : line.startsWith("-") ? "-" : " ";
      return [{ sign, text: line.slice(1), number: sign === "-" ? undefined : next++ }];
    });
}

export function Sums({ file }: { file: Pick<FileChange, "added" | "removed"> }) {
  return (
    <span className={css.sums} aria-label={t.chat.lines(file.added, file.removed)}>
      {file.added > 0 && <ins>+{file.added}</ins>} {file.removed > 0 && <del>−{file.removed}</del>}
    </span>
  );
}

export function Diff({ file, bare = false }: { file: FileChange; bare?: boolean }) {
  const rows = useMemo(() => lines(file.patch), [file.patch]);
  return (
    <figure className={css.diff} data-bare={bare || undefined}>
      {!bare && (
        <figcaption>
          <code>{file.path}</code>
          <Sums file={file} />
        </figcaption>
      )}
      <pre tabIndex={0}>
        {rows.map((row, index) =>
          row.sign === "@" ? (
            index > 0 && <span key={index} data-sign="@" />
          ) : (
            <span key={index} data-sign={row.sign}>
              <i aria-hidden="true">{row.number}</i>
              <b>{row.sign === "-" ? "−" : row.sign}</b>
              {row.text || " "}
            </span>
          ),
        )}
      </pre>
      {file.truncated && <p className={css.faint}>{t.chat.truncated}</p>}
    </figure>
  );
}
