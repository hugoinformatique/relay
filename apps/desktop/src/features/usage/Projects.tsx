import { Section } from "@/app/Page";
import { useProjects } from "@/app/data";
import type { Schemas } from "@/lib/api";
import { count, percent } from "@/lib/format";
import { useApi } from "@/lib/server";
import { t } from "@/lib/text";
import { DailyChart } from "./DailyChart";
import { add, lastDays, totalOf, useNow, weight, ZERO, type Tokens } from "./data";
import { toolName } from "./Limits";
import css from "./usage.module.css";

const text = t.usage;

type Usage = Schemas["Usage"];

/** Part de chaque projet sur la période, du plus gros au plus petit. */
export function shares(usage: Usage, days: Set<string>) {
  const rows = (usage.projects ?? []).flatMap((project) => {
    const tokens = totalOf(project, days);
    return tokens && weight(tokens) > 0 ? [{ project, total: weight(tokens) }] : [];
  });
  const whole = rows.reduce((sum, row) => sum + row.total, 0);
  return rows
    .sort((a, b) => b.total - a.total)
    .map((row) => ({ ...row, share: (100 * row.total) / whole }));
}

/** Chaque projet est un niveau d'eau : plus il a consommé, plus il remplit sa ligne. */
export function ByProject({
  server,
  usage,
  days,
  onOpen,
}: {
  server: string;
  usage: Usage;
  days: string[];
  onOpen: (project: string) => void;
}) {
  const known = useProjects(server).data ?? [];
  const rows = shares(usage, new Set(days));
  const most = rows[0]?.total ?? 1;
  if (rows.length === 0) return null;
  return (
    <Section title={text.projects}>
      <ul className={css.levels}>
        {rows.map(({ project, total, share }) => {
          const id = known.find((item) => item.id === project.project_id)?.id;
          const line = (
            <>
              <i style={{ width: `${Math.max(1.5, (100 * total) / most)}%` }} aria-hidden="true" />
              <span>
                {project.name ?? text.outside}
                <small>{project.tools.map(({ tool }) => toolName(tool)).join(", ")}</small>
              </span>
              <span>
                {text.dayTotal(count(total))}
                <small>{share < 1 ? text.lessThanOne : percent(share)}</small>
              </span>
            </>
          );
          return (
            <li key={project.project_id ?? project.name ?? "outside"}>
              {id ? (
                <button type="button" onClick={() => onOpen(id)}>
                  {line}
                </button>
              ) : (
                <div>{line}</div>
              )}
            </li>
          );
        })}
      </ul>
    </Section>
  );
}

function useProjectUsage(server: string, project: string) {
  const usage = useApi<Usage>(server, "usage", "/v1/usage?days=30").data;
  const now = useNow();
  const found = usage?.projects?.find((item) => item.project_id === project);
  if (!usage || !found) return undefined;
  const dates = lastDays(30, usage.accounts, now);
  const over = (length: number) => {
    const tokens = totalOf(found, new Set(dates.slice(-length)));
    return text.total(count(tokens ? weight(tokens) : 0), length);
  };
  return { found, dates, over };
}

/** La même mesure en une ligne, à côté d'une session du projet. */
export function ProjectTotal({ server, project }: { server: string; project: string }) {
  const known = useProjectUsage(server, project);
  if (!known) return null;
  return (
    <section>
      <h2>{text.title}</h2>
      <p>{known.over(7)}</p>
    </section>
  );
}

/** La consommation d'un seul projet, sur sa page. */
export function ProjectUsage({ server, project }: { server: string; project: string }) {
  const known = useProjectUsage(server, project);
  if (!known) return null;
  const { found, dates, over } = known;
  const days = dates.map((date) => {
    const entries = found.daily.filter((entry) => entry.date === date);
    return {
      date,
      tokens: entries.length
        ? entries.reduce<Tokens>((sum, entry) => add(sum, entry.tokens), ZERO)
        : null,
    };
  });
  return (
    <Section title={text.title}>
      <p className={css.total}>
        {over(7)}, {over(30)}
      </p>
      <DailyChart days={days} />
    </Section>
  );
}
