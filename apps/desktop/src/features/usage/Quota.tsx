import { percent, when } from "@/lib/format";
import { t } from "@/lib/text";
import { FIVE_HOURS, SEVEN_DAYS, type Reading, type Window } from "./advice";
import { level } from "./data";
import css from "./quota.module.css";
import meter from "./usage.module.css";

const text = t.usage.quota;

/** Les deux fenêtres d'un compte, en barres fines. `full` : chiffres toujours écrits, en colonnes. */
export function QuotaBars({
  account,
  reading,
  now,
  full,
}: {
  account: string;
  reading: Reading;
  now: number;
  full?: boolean;
}) {
  return (
    <span className={css.bars} data-full={full}>
      {([FIVE_HOURS, SEVEN_DAYS] as const).map((minutes) => (
        <Bar
          key={minutes}
          account={account}
          minutes={minutes}
          window={reading[minutes]}
          now={now}
          full={full}
        />
      ))}
    </span>
  );
}

function Bar({
  account,
  minutes,
  window,
  now,
  full,
}: {
  account: string;
  minutes: typeof FIVE_HOURS | typeof SEVEN_DAYS;
  window: Window | undefined;
  now: number;
  full?: boolean;
}) {
  const name = text.spans[minutes];
  const hint = !window
    ? text.unknown(name)
    : window.renewed
      ? text.renewed(name)
      : text.used(
          percent(window.used),
          name,
          window.resetsAt === null ? undefined : when(window.resetsAt, now),
        );
  const state = window ? level(window.used) : "normal";
  const value = window && Math.min(100, Math.max(0, window.used));
  return (
    <span className={css.window} title={hint}>
      <span aria-hidden="true">{text.short[minutes]}</span>
      <span
        className={`${meter.meter} ${css.bar}`}
        data-level={state}
        data-unknown={!window || undefined}
        role="meter"
        aria-label={`${account}, ${hint}`}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={value === undefined ? undefined : Math.round(value)}
        aria-valuetext={window && !window.renewed ? undefined : hint}
      >
        <span style={{ width: `${value ?? 0}%` }} />
      </span>
      {(full === true || (window && state !== "normal")) && (
        <span className={css.value} data-level={state} aria-hidden="true">
          {window && percent(window.used)}
        </span>
      )}
    </span>
  );
}
