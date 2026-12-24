import type { ReactNode } from "react";
import { Section } from "@/app/Page";
import { context, folder } from "@/features/config/shared";
import type { Schemas } from "@/lib/api";
import { count, percent } from "@/lib/format";
import { api, useAction, useApi } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, FailureNotice } from "@/ui";
import { readingOf } from "./habits";
import css from "./usage.module.css";

const text = t.usage.savings;

type Finding = Schemas["Finding"];

/** Une conversation à ouvrir, avec un message déjà écrit que l'on relit avant de l'envoyer. */
export interface Ask {
  draft: string;
  cwd: string | undefined;
  account: string | undefined;
}

/** Ce qui ferait consommer moins : les réglages à rétablir, puis les habitudes mesurées. */
export function Savings({
  server,
  usage,
  accounts,
  days,
  onAsk,
}: {
  server: string;
  usage: Schemas["Usage"];
  accounts: Schemas["Account"][] | undefined;
  days: string[];
  onAsk: (ask: Ask) => void;
}) {
  // Un agent plus ancien répond `not_found` : les mesures suffisent alors.
  const advice = useApi<Schemas["Advice"]>(server, "config", "/v1/advice", {
    refetchInterval: 30_000,
  });
  const fix = useAction(async ({ id }: Finding) => {
    // Même après un refus : le réglage a pu changer entre-temps.
    await api(server, "POST", `/v1/advice/${id}/fix`).finally(() => advice.refetch());
  });
  const { cached, average, habits, costly } = readingOf(usage, new Set(days));
  const { short } = context(accounts);
  const findings = advice.data?.findings ?? [];
  if (cached === null && findings.length === 0) return null;

  const failure = fix.error ?? (advice.error?.code === "not_found" ? null : advice.error);
  const settings = findings.filter((finding) => finding.kind !== "long_instructions");
  const instructions = findings.filter((finding) => finding.kind === "long_instructions");
  const calm = advice.isSuccess && findings.length === 0 && costly.length === 0;
  return (
    <Section title={text.title}>
      {cached !== null && (
        <div className={css.cache} data-low={cached < 50 || undefined}>
          <i style={{ width: `${cached}%` }} aria-hidden="true" />
          <strong>{percent(cached)}</strong>
          <p>{text.cached}</p>
        </div>
      )}
      {(findings.length > 0 || costly.length > 0) && (
        <ul className={css.advice}>
          {settings.map((finding) => (
            <Tip
              key={finding.id}
              title={text.settings[finding.kind].title}
              action={
                finding.fixable && (
                  <Button
                    busy={fix.isPending && fix.variables.id === finding.id}
                    onClick={() => fix.mutate(finding)}
                  >
                    {text.restore}
                  </Button>
                )
              }
            >
              {text.settings[finding.kind].body} {where(finding, short)}
            </Tip>
          ))}
          {costly.map((habit) => (
            <Tip key={habit} title={text.habits[habit].title}>
              {habit === "long"
                ? text.habits.long.body(count(average ?? 0))
                : habit === "pauses"
                  ? text.habits.pauses.body(habits.cold_resumes, count(habits.cold_resume_tokens))
                  : text.habits.switches.body(
                      habits.model_switches,
                      count(habits.model_switch_tokens),
                    )}
            </Tip>
          ))}
          {instructions.map((finding) => {
            const project = finding.project_path && folder(finding.project_path);
            return (
              <Tip
                key={finding.id}
                title={project ? text.instructions.project(project) : text.instructions.user}
                action={
                  <Button
                    onClick={() =>
                      onAsk({
                        draft: text.instructions.draft(short(finding.path)),
                        cwd: finding.project_path ?? undefined,
                        account: finding.account_id ?? undefined,
                      })
                    }
                  >
                    {text.instructions.ask}
                  </Button>
                }
              >
                {text.instructions.body(finding.lines ?? 0)}
              </Tip>
            );
          })}
        </ul>
      )}
      {failure && <FailureNotice failure={failure} />}
      <p className={css.quiet} role="status">
        {fix.isSuccess ? text.restored(named(fix.variables)) : calm ? text.calm : ""}
      </p>
    </Section>
  );
}

const named = (finding: Finding) => finding.setting?.replace(/^env\./, "") ?? "";

function where(finding: Finding, short: (path: string) => string): string {
  const name = named(finding);
  const path = short(finding.path);
  return finding.fixable
    ? text.where(name, path)
    : text.byHand(name, path, finding.lines ?? undefined);
}

function Tip({
  title,
  action,
  children,
}: {
  title: string;
  action?: ReactNode;
  children: ReactNode;
}) {
  return (
    <li>
      <div>
        <h3>{title}</h3>
        <p>{children}</p>
      </div>
      {action}
    </li>
  );
}
