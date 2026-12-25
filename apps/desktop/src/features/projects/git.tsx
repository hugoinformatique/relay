import { GitBranch } from "@phosphor-icons/react";
import { useEffect } from "react";
import type { Project, ProjectDetail, Schemas } from "@/lib/api";
import { api, client, useApi } from "@/lib/server";
import { t } from "@/lib/text";
import css from "./projects.module.css";

const text = t.shell.project;
const LETTERS: Record<Schemas["ChangeKind"], string> = {
  added: "A",
  modified: "M",
  deleted: "D",
  renamed: "R",
  untracked: "N",
  conflicted: "!",
};

/** Git ne prévient pas l'agent : tant que l'écran est visible, on relit. */
const LIVE = { refetchInterval: 5000 };

/** `folder` : une copie de travail, plutôt que le dossier principal du projet. */
export function useDetail(server: string, id: string, folder?: string) {
  const place = folder ? `?folder=${encodeURIComponent(folder)}` : "";
  const detail = useApi<ProjectDetail>(server, "projects", `/v1/projects/${id}${place}`, LIVE);
  const { data } = detail;
  // La barre latérale ne relit pas aussi souvent : elle suit ce que ce panneau vient d'apprendre.
  useEffect(() => {
    if (!data || folder) return;
    client.setQueryData<Project[]>([server, "projects", "/v1/projects"], (list) =>
      list?.map((project) => (project.id === data.id ? { ...project, git: data.git } : project)),
    );
  }, [server, data, folder]);
  return detail;
}
/** Retire une copie de travail. L'agent refuse si une session y est ouverte ou s'il s'y perdrait quelque chose. */
export const removeCopy = (server: string, project: string, path: string) =>
  api<Schemas["RemovedCopy"]>(
    server,
    "DELETE",
    `/v1/projects/${project}/copies?path=${encodeURIComponent(path)}`,
  );

export const useBranches = (server: string, id: string) =>
  useApi<Schemas["Branch"][]>(server, "projects", `/v1/projects/${id}/branches`);

/** « À jour », « 2 à envoyer, 1 à récupérer » ou « Pas encore envoyée ». */
export function syncText(branch: Pick<Schemas["Branch"], "upstream" | "ahead" | "behind">): string {
  if (!branch.upstream) return text.noUpstream;
  const parts = [
    branch.ahead ? text.ahead(branch.ahead) : "",
    branch.behind ? text.behind(branch.behind) : "",
  ].filter(Boolean);
  return parts.join(", ") || text.upToDate;
}

export function BranchName({ git }: { git: Schemas["GitSummary"] }) {
  return (
    <span className={css.branch}>
      <GitBranch size={15} aria-hidden="true" />
      <span className={css.main}>{git.branch ?? text.detached}</span>
    </span>
  );
}

export function Files({ detail }: { detail: ProjectDetail }) {
  if (detail.files.length === 0) return <p className={css.quiet}>{text.clean}</p>;
  return (
    <>
      <ul className={css.files}>
        {detail.files.map((file) => {
          const cut = file.path.lastIndexOf("/") + 1;
          return (
            <li key={`${file.path} ${file.staged}`} title={file.path}>
              <span
                className={css.kind}
                data-kind={file.change}
                role="img"
                aria-label={text.kinds[file.change]}
                title={text.kinds[file.change]}
              >
                {LETTERS[file.change]}
              </span>
              <span className={css.path}>
                <span>{file.path.slice(0, cut)}</span>
                <strong>{file.path.slice(cut)}</strong>
              </span>
              {file.staged && (
                <span
                  className={css.staged}
                  role="img"
                  aria-label={text.staged}
                  title={text.staged}
                >
                  ✓
                </span>
              )}
            </li>
          );
        })}
      </ul>
      {detail.files_truncated && <p className={css.quiet}>{text.truncated}</p>}
    </>
  );
}
