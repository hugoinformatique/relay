import type { Schemas } from "@/lib/api";
import { add, totalOf, ZERO } from "./data";

export type Habits = Schemas["Habits"];

/** Au-delà, relire la conversation pèse plus lourd que d'y répondre. Seuil propre à Relay. */
export const LONG = 100_000;
/** En dessous de cette part de ce qui est lu sans cache, en parler serait du bruit. */
const NOTABLE = 0.05;

const NONE: Required<Habits> = {
  replies: 0,
  context_tokens: 0,
  cold_resumes: 0,
  cold_resume_tokens: 0,
  model_switches: 0,
  model_switch_tokens: 0,
};

export interface Reading {
  /** Part relue depuis le cache, en pour cent. `null` si rien n'a été relevé. */
  cached: number | null;
  /** Tokens relus pour une réponse, en moyenne. */
  average: number | null;
  habits: Required<Habits>;
  /** Habitudes assez coûteuses pour être signalées, de la plus lourde à la plus légère. */
  costly: ("long" | "pauses" | "switches")[];
}

/** Ce que la période dit de la façon de travailler, sans rien supposer de ce qui manque. */
export function readingOf(usage: Schemas["Usage"], days: Set<string>): Reading {
  const tokens = usage.accounts.map((account) => totalOf(account, days) ?? ZERO).reduce(add, ZERO);
  const fresh = tokens.input + tokens.cache_write;
  const read = fresh + tokens.cache_read;
  const habits = { ...NONE };
  for (const entry of usage.accounts.flatMap((account) => account.daily)) {
    if (!entry.habits || !days.has(entry.date)) continue;
    for (const key of Object.keys(NONE) as (keyof Habits)[]) habits[key] += entry.habits[key] ?? 0;
  }
  const average = habits.replies ? habits.context_tokens / habits.replies : null;
  const wasted = (
    [
      ["pauses", habits.cold_resume_tokens],
      ["switches", habits.model_switch_tokens],
    ] as const
  )
    .filter(([, lost]) => lost >= LONG && lost >= NOTABLE * fresh)
    .sort((a, b) => b[1] - a[1])
    .map(([name]) => name);
  return {
    cached: read ? (100 * tokens.cache_read) / read : null,
    average,
    habits,
    costly: [...(average !== null && average >= LONG ? (["long"] as const) : []), ...wasted],
  };
}
