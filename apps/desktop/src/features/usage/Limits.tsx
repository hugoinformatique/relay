import type { Account, Schemas } from "@/lib/api";
import { ago, percent, when } from "@/lib/format";
import { t } from "@/lib/text";
import { level, type AccountUsage } from "./data";
import { Meter } from "./Meter";
import css from "./usage.module.css";

const text = t.usage;
const FIVE_HOURS = 300;
const SEVEN_DAYS = 10_080;

export const toolName = (tool: Schemas["ToolId"]) => (tool === "claude" ? "Claude Code" : "Codex");

export function AccountLimits({
  usage,
  account,
  now,
}: {
  usage: AccountUsage;
  account: Account | undefined;
  now: number;
}) {
  const label = account?.label ?? toolName(usage.tool);
  const plan = usage.plan ?? account?.plan;
  const about = [
    label === toolName(usage.tool) ? null : toolName(usage.tool),
    plan ? text.plan(plan) : null,
  ]
    .filter(Boolean)
    .join(", ");
  const rates = usage.rate_limits;
  const windows = rates
    ? [...new Set([FIVE_HOURS, SEVEN_DAYS, ...rates.limits.map((l) => l.window_minutes)])].sort(
        (a, b) => a - b,
      )
    : [];

  return (
    <li className={css.account}>
      <div className={css.who}>
        <h3>{label}</h3>
        {about && <p>{about}</p>}
        {rates && <p>{text.observed(ago(rates.observed_at_ms, now))}</p>}
      </div>
      {rates ? (
        <div className={css.windows}>
          {windows.map((minutes) => (
            <Window
              key={minutes}
              account={label}
              minutes={minutes}
              limit={rates.limits.find((limit) => limit.window_minutes === minutes)}
              now={now}
            />
          ))}
        </div>
      ) : (
        <div className={css.missing}>
          <strong>{text.limitsMissing}</strong>
          <p>{text.limitsWhy[usage.tool]}</p>
        </div>
      )}
    </li>
  );
}

function Window({
  account,
  minutes,
  limit,
  now,
}: {
  account: string;
  minutes: number;
  limit: Schemas["RateLimit"] | undefined;
  now: number;
}) {
  const name = text.window(minutes);
  const expired = limit?.resets_at_ms != null && limit.resets_at_ms <= now;
  if (!limit || expired) {
    return (
      <div className={css.window}>
        <h4>{name}</h4>
        <p className={css.absent}>{limit ? text.renewed : text.noData}</p>
        <p>{limit ? text.renewedBody : text.missingWindow}</p>
      </div>
    );
  }
  const state = level(limit.used_percent);
  return (
    <div className={css.window} data-level={state}>
      <h4>{name}</h4>
      <p className={css.value}>
        <strong>{percent(limit.used_percent)}</strong> {text.used}
      </p>
      <Meter label={text.meter(account, name)} percent={limit.used_percent} />
      {state !== "normal" && <p className={css.alert}>{text[state]}</p>}
      <p>
        {limit.resets_at_ms == null
          ? text.resetUnknown
          : text.resets(when(limit.resets_at_ms, now))}
      </p>
    </div>
  );
}
