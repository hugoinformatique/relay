/** Le rythme d'une tâche en toutes lettres, et le calcul de son prochain passage sur cet appareil. */
import type { Schemas } from "@/lib/api";
import { t } from "@/lib/text";

type Rhythm = Schemas["Rhythm"];
type Weekday = Schemas["Weekday"];

const text = t.routines;
export const WEEK: Weekday[] = [
  "monday",
  "tuesday",
  "wednesday",
  "thursday",
  "friday",
  "saturday",
  "sunday",
];
const DAY = 86_400_000;

export const deviceZone = (): string => Intl.DateTimeFormat().resolvedOptions().timeZone;

/** `09:05` se lit « 9:05 ». */
export const clock = (at: string): string => at.replace(/^0/, "");

const two = (value: number) => `${value}`.padStart(2, "0");
export const hourOf = (at: number): string => {
  const date = new Date(at);
  return `${date.getHours()}:${two(date.getMinutes())}`;
};

const month = new Intl.DateTimeFormat("fr-FR", { month: "long" });
const weekday = new Intl.DateTimeFormat("fr-FR", { weekday: "long" });
const midnight = (at: number) => new Date(at).setHours(0, 0, 0, 0);

/** « 3 janvier », « 1er mars 2028 ». */
export function dayOf(at: number, now = Date.now()): string {
  const date = new Date(at);
  const number = date.getDate() === 1 ? "1er" : `${date.getDate()}`;
  const year = date.getFullYear() === new Date(now).getFullYear() ? "" : ` ${date.getFullYear()}`;
  return `${number} ${month.format(date)}${year}`;
}

/** « aujourd’hui à 9:00 », « demain à 9:00 », « le vendredi 1er janvier à 9:00 ». */
export function moment(at: number, now = Date.now()): string {
  const days = Math.round((midnight(at) - midnight(now)) / DAY);
  const hour = hourOf(at);
  if (days === 0) return text.today(hour);
  if (days === 1) return text.tomorrow(hour);
  if (days === -1) return text.yesterday(hour);
  return text.dated(`${weekday.format(at)} ${dayOf(at, now)}`, hour);
}

function list(words: string[]): string {
  return words.length < 2
    ? (words[0] ?? "")
    : `${words.slice(0, -1).join(", ")} et ${words.at(-1)}`;
}

/** « tous les jours à 9:00 », « le lundi et le jeudi à 18:30 », « le 1er du mois à 8:00 ». */
export function rhythmText(rhythm: Rhythm, now = Date.now()): string {
  if (rhythm.type === "once") {
    const at = rhythm.at_ms;
    return text.once(text.dated(dayOf(at, now), hourOf(at)));
  }
  if (rhythm.type === "monthly") return text.monthly(rhythm.day, clock(rhythm.at));
  const chosen = WEEK.filter((day) => rhythm.days.includes(day));
  const at = clock(rhythm.at);
  if (chosen.length === 7) return text.everyDay(at);
  if (chosen.length === 5 && chosen.at(-1) === "friday") return text.workDays(at);
  return text.weekly(list(chosen.map((day) => `le ${text.days[WEEK.indexOf(day)]}`)), at);
}

/** Premier passage après `now`, à l'heure de cet appareil. `undefined` s'il n'y en a pas. */
export function nextRun(rhythm: Rhythm, now = Date.now()): number | undefined {
  if (rhythm.type === "once") return rhythm.at_ms > now ? rhythm.at_ms : undefined;
  const [hour, minute] = rhythm.at.split(":").map(Number);
  if (hour === undefined || minute === undefined) return undefined;
  const today = new Date(now);
  for (let ahead = 0; ahead < 70; ahead++) {
    const date = new Date(today.getFullYear(), today.getMonth(), today.getDate() + ahead);
    const wanted =
      rhythm.type === "weekly"
        ? rhythm.days.includes(WEEK[(date.getDay() + 6) % 7]!)
        : // Un mois plus court passe son dernier jour.
          date.getDate() ===
          Math.min(rhythm.day, new Date(date.getFullYear(), date.getMonth() + 1, 0).getDate());
    const at = date.setHours(hour, minute, 0, 0);
    if (wanted && at > now) return at;
  }
  return undefined;
}

/** `2027-01-03` et `17:10` à l'heure de l'appareil. */
export function localTime(day: string, at: string): number | undefined {
  const found = new Date(`${day}T${at}`).getTime();
  return Number.isNaN(found) ? undefined : found;
}

export const isoDay = (at: number): string => {
  const date = new Date(at);
  return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
};

/** La raison d'un passage, en français, même pour un code que cette app ne connaît pas. */
export function reasonText(code: string): string {
  const known = text.reasons[code];
  if (known) return known;
  const failure = t.failure(code);
  return failure.what === t.failure("").what ? text.unknownReason(code) : failure.what;
}

/** Ce qu'un passage a donné, avec sa raison. */
export function outcomeText(run: Schemas["RoutineRun"]): string {
  const said = text.outcome[run.outcome];
  return run.reason ? `${said} : ${reasonText(run.reason)}` : said;
}

export const toneOf = (run: Schemas["RoutineRun"]): "warn" | "danger" | undefined =>
  run.outcome === "failed"
    ? "danger"
    : run.outcome === "waiting" || run.outcome === "skipped" || run.outcome === "limited"
      ? "warn"
      : undefined;
