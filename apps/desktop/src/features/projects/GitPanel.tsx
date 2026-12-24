import { ProjectTotal } from "@/features/usage/Projects";
import type { Project } from "@/lib/api";
import { t } from "@/lib/text";
import { FailureNotice, Spinner } from "@/ui";
import { BranchName, Files, syncText, useDetail } from "./git";
import { Graph } from "./Graph";
import css from "./projects.module.css";

const text = t.shell.project;

/** L'état Git du projet, à côté du terminal où l'agent travaille. */
export function GitPanel({
  server,
  project,
  working,
}: {
  server: string;
  project: Project;
  /** L'agent de cette session travaille. */
  working: boolean;
}) {
  const detail = useDetail(server, project.id);
  const git = detail.data?.git ?? project.git;
  return (
    <div className={css.panel}>
      {git && (
        <section>
          <BranchName git={git} />
          <p className={css.quiet}>{syncText(git)}</p>
        </section>
      )}
      <section>
        <h2>{text.changes}</h2>
        {detail.data ? (
          <Files detail={detail.data} />
        ) : detail.error ? (
          <FailureNotice failure={detail.error} />
        ) : (
          <Spinner />
        )}
      </section>
      <section>
        <h2>{text.branches}</h2>
        <Graph server={server} project={detail.data ?? project} limit={14} working={working} />
      </section>
      <ProjectTotal server={server} project={project.id} />
    </div>
  );
}
