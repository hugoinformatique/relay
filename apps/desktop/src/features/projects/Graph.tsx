import { FolderSimple } from "@phosphor-icons/react";
import { useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Project, Schemas } from "@/lib/api";
import { ago } from "@/lib/format";
import { useApi } from "@/lib/server";
import { t } from "@/lib/text";
import { FailureNotice, Spinner } from "@/ui";
import { Pulse } from "@/ui/Water";
import { draw, named, trace, type Row } from "./lanes";
import css from "./graph.module.css";

const text = t.shell.project;
const HEIGHT = 46;
const EDGE = 9;
const GAP = 16;
/** Au-delà, les couloirs se resserrent : le texte garde sa place. */
const ROOM = 76;

/** Les branches du projet, dessinées : où elles s'écartent, où elles se rejoignent, où en est la vôtre. */
export function Graph({
  server,
  project,
  folder,
  limit,
  working = false,
}: {
  server: string;
  project: Project;
  /** Copie de travail d'où regarder les branches. */
  folder?: string;
  limit: number;
  /** Un agent travaille dans ce dossier. */
  working?: boolean;
}) {
  const { data, error } = useApi<Schemas["Graph"]>(
    server,
    "projects",
    `/v1/projects/${project.id}/graph?limit=${limit}${folder ? `&folder=${encodeURIComponent(folder)}` : ""}`,
    // Git ne prévient pas l'agent : tant que le dessin est visible, on relit.
    { refetchInterval: 5000 },
  );
  const { git } = project;
  const changes = git ? git.modified + git.staged + git.untracked + git.conflicted : 0;
  const drawn = useMemo(() => data && draw(data, changes > 0), [data, changes]);
  const fresh = useFresh(drawn?.rows);
  if (error) return <FailureNotice failure={error} />;
  if (!data || !drawn) return <Spinner />;
  if (data.commits.length === 0) return <p className={css.quiet}>{text.noCommit}</p>;

  const gap = drawn.lanes > 1 ? Math.min(GAP, ROOM / (drawn.lanes - 1)) : 0;
  const x = (lane: number) => EDGE + lane * gap;
  const width = x(drawn.lanes - 1) + EDGE;
  const more = drawn.rows.at(-1)?.lines.some((line) => line.part !== "above") ?? false;
  return (
    <>
      <ol className={css.graph} data-more={more || undefined} aria-label={text.history}>
        {drawn.rows.map((row) => {
          const { item } = row;
          const id = item?.commit.hash ?? "work";
          const refs = item ? named(item) : [];
          const head = item !== undefined && item.commit.hash === data.head;
          return (
            <li key={id} data-new={fresh.has(id) || undefined}>
              <span className={css.lanes} style={{ width }} aria-hidden="true">
                <svg width={width} height={HEIGHT}>
                  {row.lines.map((line) => (
                    <path
                      key={`${line.part} ${line.from} ${line.to}`}
                      d={trace(line, x, HEIGHT)}
                      data-tint={line.tint}
                      data-soft={line.soft}
                    />
                  ))}
                  {item && (
                    <circle
                      cx={x(row.lane)}
                      cy={HEIGHT / 2}
                      r={head ? 6 : item.parents.length > 1 ? 3.5 : 4.5}
                      data-tint={row.tint}
                      data-head={head || undefined}
                    />
                  )}
                </svg>
                {!item && (
                  <span className={css.work} style={{ left: x(row.lane) }} data-tint={row.tint}>
                    {working ? <Pulse size={16} /> : <i />}
                  </span>
                )}
              </span>
              {item ? (
                <span
                  className={css.told}
                  title={`${item.commit.subject}\n${item.commit.short_hash}`}
                >
                  <span>{item.commit.subject}</span>
                  <small>
                    {refs.map((ref) => (
                      <strong
                        key={ref.name}
                        data-tint={row.tint}
                        title={ref.worktree ? `${ref.name}, ${text.elsewhere}` : ref.name}
                      >
                        <span className="visually-hidden">{text.branch} </span>
                        {ref.name}
                        {ref.worktree && (
                          <>
                            <FolderSimple size={13} aria-hidden="true" />
                            <span className="visually-hidden">, {text.elsewhere}</span>
                          </>
                        )}
                      </strong>
                    ))}
                    <span>
                      {/* À côté d'un nom de branche, la date compte plus que l'auteur. */}
                      {refs.length === 0 && `${item.commit.author}, `}
                      {ago(item.commit.committed_at_ms)}
                    </span>
                  </small>
                </span>
              ) : (
                <span className={css.told}>
                  <span>{working ? text.atWork : text.uncommitted}</span>
                  <small>{t.shell.nav.changes(changes)}</small>
                </span>
              )}
            </li>
          );
        })}
      </ol>
      {data.others > 0 && <p className={css.quiet}>{text.otherBranches(data.others)}</p>}
    </>
  );
}

/** Lignes apparues depuis le premier affichage : elles seules poussent sous les yeux. */
function useFresh(rows: Row[] | undefined): Set<string> {
  const known = useRef<Set<string>>(undefined);
  const [fresh, setFresh] = useState<Set<string>>(() => new Set());
  useLayoutEffect(() => {
    if (!rows) return;
    const ids = rows.map(({ item }) => item?.commit.hash ?? "work");
    const added = known.current ? ids.filter((id) => !known.current?.has(id)) : [];
    known.current = new Set([...(known.current ?? []), ...ids]);
    if (added.length > 0) setFresh(new Set(added));
  }, [rows]);
  return fresh;
}
