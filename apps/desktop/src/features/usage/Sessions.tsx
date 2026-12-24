import { labelOf, projectOf } from "@/app/layout";
import type { Project, Schemas, Session } from "@/lib/api";
import { count, percent } from "@/lib/format";
import { t } from "@/lib/text";
import { level, weight } from "./data";
import { Meter } from "./Meter";
import css from "./usage.module.css";

const text = t.usage;
const money = new Intl.NumberFormat("fr-FR", {
  style: "currency",
  currency: "USD",
  currencyDisplay: "narrowSymbol",
});

export function Sessions({
  usage,
  sessions,
  projects,
  onOpen,
}: {
  usage: Schemas["SessionUsage"][];
  sessions: Session[] | undefined;
  projects: Project[];
  onOpen: (session: string) => void;
}) {
  // L'agent garde les conversations des terminaux interrompus : ils ne sont plus « en cours ».
  const rows = usage
    .map((entry) => ({ entry, session: sessions?.find((s) => s.id === entry.session_id) }))
    .filter(({ session }) => !sessions || session?.state === "running");
  if (!rows.length) return <p className={css.quiet}>{text.noSessions}</p>;
  return (
    <ul className={css.rows}>
      {rows.map(({ entry, session }) => {
        const name = session ? labelOf(session) : text.unnamed;
        const project = session && projectOf(session.cwd, projects)?.name;
        const model = entry.model ?? `${text.model} ${text.noData}`;
        const context = entry.context_used_percent;
        return (
          <li key={entry.session_id} className={css.session}>
            <div className={css.who}>
              <h3>
                {session ? (
                  <button type="button" onClick={() => onOpen(session.id)}>
                    {name}
                  </button>
                ) : (
                  name
                )}
              </h3>
              <p>{project ? `${project}, ${model}` : model}</p>
            </div>
            <dl>
              <div data-level={context == null ? undefined : level(context)}>
                <dt>{text.context}</dt>
                <dd>{context == null ? text.noData : percent(context)}</dd>
                {context != null && <Meter label={text.contextMeter(name)} percent={context} />}
                {context != null && level(context) !== "normal" && (
                  <dd className={css.alert}>{text.contextHigh}</dd>
                )}
              </div>
              <div>
                <dt>{text.tokens}</dt>
                <dd>{entry.tokens ? count(weight(entry.tokens)) : text.noData}</dd>
              </div>
              <div>
                <dt>{text.cost}</dt>
                <dd>{entry.cost_usd == null ? text.noData : money.format(entry.cost_usd)}</dd>
                {entry.cost_usd != null && <dt>{text.costIncluded}</dt>}
              </div>
            </dl>
          </li>
        );
      })}
    </ul>
  );
}
