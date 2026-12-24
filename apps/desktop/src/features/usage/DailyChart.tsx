import { useRef, useState, type KeyboardEvent } from "react";
import { count } from "@/lib/format";
import { t } from "@/lib/text";
import { parseDay, weight, type Tokens } from "./data";
import css from "./usage.module.css";

const text = t.usage;
const long = new Intl.DateTimeFormat("fr-FR", { weekday: "long", day: "numeric", month: "long" });
const short = new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "short" });
const PARTS = [
  ["input", text.input],
  ["output", text.output],
  ["cache_read", text.cacheRead],
  ["cache_write", text.cacheWrite],
] as const;

export interface Day {
  date: string;
  tokens: Tokens | null;
}

/** Plus petit repère rond au-dessus du maximum. */
export function ceiling(max: number): number {
  if (max <= 0) return 1;
  const unit = 10 ** Math.floor(Math.log10(max));
  return ([1, 2, 4, 5, 10].find((step) => step * unit >= max) ?? 10) * unit;
}

const describe = ({ date, tokens }: Day) => {
  const day = long.format(parseDay(date));
  if (!tokens) return `${day} : ${text.dayNone}`;
  const parts = PARTS.map(([key, label]) => `${label.toLowerCase()} ${count(tokens[key])}`);
  return `${day} : ${text.dayTotal(count(weight(tokens)))}, ${parts.join(", ")}`;
};

export function DailyChart({ days }: { days: Day[] }) {
  const group = useRef<HTMLDivElement>(null);
  const [focused, setFocused] = useState<string>();
  const [shown, setShown] = useState<number>();
  const top = ceiling(Math.max(0, ...days.map((day) => (day.tokens ? weight(day.tokens) : 0))));
  const found = days.findIndex((day) => day.date === focused);
  const current = found < 0 ? days.length - 1 : found;
  const every = days.length > 10 ? 7 : 1;
  const tip = shown === undefined ? undefined : days[shown];
  const at = ((shown ?? 0) + 0.5) / days.length;

  const move = (event: KeyboardEvent) => {
    if (event.key === "Escape") return setShown(undefined);
    const next = {
      ArrowLeft: current - 1,
      ArrowRight: current + 1,
      Home: 0,
      End: days.length - 1,
    }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    const index = Math.min(days.length - 1, Math.max(0, next));
    group.current?.querySelectorAll("button")[index]?.focus();
  };

  return (
    <div className={css.chart}>
      <div className={css.scale} aria-hidden="true">
        <span>{count(top)}</span>
        <span>{count(top / 2)}</span>
        <span>0</span>
      </div>
      <div className={css.plot}>
        <div
          ref={group}
          className={css.bars}
          role="group"
          aria-label={text.chart}
          onKeyDown={move}
          onPointerLeave={() => setShown(undefined)}
        >
          {days.map((day, index) => (
            <button
              key={day.date}
              type="button"
              className={css.slot}
              tabIndex={index === current ? 0 : -1}
              aria-label={describe(day)}
              onFocus={() => {
                setFocused(day.date);
                setShown(index);
              }}
              onBlur={() => setShown(undefined)}
              onPointerEnter={() => setShown(index)}
            >
              {day.tokens && <span style={{ height: `${(weight(day.tokens) / top) * 100}%` }} />}
            </button>
          ))}
        </div>
        <div className={css.axis} aria-hidden="true">
          {days.map((day, index) => (
            <span key={day.date}>
              {(days.length - 1 - index) % every === 0 && (
                <em data-last={index === days.length - 1 && every > 1 ? "" : undefined}>
                  {short.format(parseDay(day.date))}
                </em>
              )}
            </span>
          ))}
        </div>
        {tip && (
          // La bulle répète le nom accessible du jour : inutile de la faire lire deux fois.
          <div
            className={css.tip}
            style={{ left: `${at * 100}%`, translate: `${-at * 100}% 0` }}
            aria-hidden="true"
          >
            <p>{long.format(parseDay(tip.date))}</p>
            {tip.tokens ? (
              <dl>
                <dt>{text.sum}</dt>
                <dd>{count(weight(tip.tokens))}</dd>
                {PARTS.map(([key, label]) => (
                  <div key={key}>
                    <dt>{label}</dt>
                    <dd>{count(tip.tokens?.[key] ?? 0)}</dd>
                  </div>
                ))}
              </dl>
            ) : (
              <p>{text.dayNone}</p>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
