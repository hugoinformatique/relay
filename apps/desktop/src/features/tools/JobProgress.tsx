import type { Job } from "@/lib/api";
import { t } from "@/lib/text";
import { Notice } from "@/ui";
import css from "./tools.module.css";

const text = t.tools;

/** Commande exécutée et ses dernières lignes, telles que l'outil les écrit. */
export function JobProgress({ job, name }: { job: Job; name: string }) {
  const lines = job.output.trimEnd().split("\n").slice(-60).join("\n");
  return (
    <div className={css.job}>
      {job.state === "failed" ? (
        <Notice tone="danger" title={text.jobFailed(name)}>
          {text.jobFix}
        </Notice>
      ) : (
        <p>
          {text.running} <code>{job.command}</code>
        </p>
      )}
      {lines && <pre>{lines}</pre>}
    </div>
  );
}
