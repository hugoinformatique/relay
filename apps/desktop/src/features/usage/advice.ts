import type { Account, Schemas } from "@/lib/api";

export const FIVE_HOURS = 300;
export const SEVEN_DAYS = 10_080;

/** Reste qu'un compte doit garder sur chaque fenêtre pour être conseillé sans réserve. */
const COMFORT = { [FIVE_HOURS]: 15, [SEVEN_DAYS]: 10 };
const WEIGHT = { [FIVE_HOURS]: 1, [SEVEN_DAYS]: 2 };
/** Une échéance presse dans le dernier cinquième de sa fenêtre, s'il y reste de quoi faire. */
const SOON = 0.2;
const WORTH = 30;

type Minutes = typeof FIVE_HOURS | typeof SEVEN_DAYS;

export interface Window {
  used: number;
  /** Inconnue après un renouvellement, ou quand l'outil ne l'a pas dite. */
  resetsAt: number | null;
  renewed: boolean;
}

/** Ce que l'on sait des deux fenêtres d'un compte. Une fenêtre absente est inconnue. */
export type Reading = Partial<Record<Minutes, Window>>;

type Usage = Pick<Schemas["AccountUsage"], "rate_limits" | "renewed_minutes">;

export interface Candidate {
  id: string;
  default: boolean;
  login: Account["login"];
  usage?: Usage;
  /** Une session de ce compte vient d'être refusée, limite atteinte. */
  refused?: boolean;
}

export type Reason =
  | { kind: "expiring"; window: Minutes; resetsAt: number; rest: number }
  | { kind: "room"; rest: number }
  | { kind: "least"; rest: number }
  | { kind: "unknown" }
  | { kind: "blocked"; resetsAt: number | null };

export interface Advice {
  accountId: string;
  reason: Reason;
  /** Tous les autres comptes connectés sont à leur limite. */
  only?: boolean;
}

export function readingOf(usage: Usage | undefined, now: number): Reading {
  const reading: Reading = {};
  for (const minutes of [FIVE_HOURS, SEVEN_DAYS] as const) {
    const limit = usage?.rate_limits?.limits.find((item) => item.window_minutes === minutes);
    const passed = limit?.resets_at_ms != null && limit.resets_at_ms <= now;
    if (limit && !passed) {
      reading[minutes] = {
        used: limit.used_percent,
        resetsAt: limit.resets_at_ms ?? null,
        renewed: false,
      };
    } else if (passed || usage?.renewed_minutes?.includes(minutes)) {
      reading[minutes] = { used: 0, resetsAt: null, renewed: true };
    }
  }
  return reading;
}

const known = (reading: Reading) =>
  ([FIVE_HOURS, SEVEN_DAYS] as const).flatMap((minutes) => {
    const window = reading[minutes];
    return window ? [{ minutes, ...window }] : [];
  });

/**
 * Limite atteinte : une fenêtre pleine, ou un refus que rien n'a démenti depuis. `until` est le
 * retour du compte, quand toutes les fenêtres pleines disent leur heure.
 */
export function limitOf(reading: Reading, refused = false): { until: number | null } | undefined {
  const windows = known(reading);
  const full = windows.filter((window) => window.used >= 100);
  if (full.length === 0) {
    return refused && !windows.some((window) => window.renewed) ? { until: null } : undefined;
  }
  const hours = full.flatMap((window) => window.resetsAt ?? []);
  return { until: hours.length === full.length ? Math.max(...hours) : null };
}

interface Seen {
  account: Candidate;
  reading: Reading;
}

const least = ({ reading }: Seen) => Math.min(...known(reading).map((window) => 100 - window.used));

/** Le plus de marge d'abord. À moins d'un point près : le compte par défaut, puis la liste. */
function byRoom(pool: Seen[]): Seen[] {
  const left = [...pool];
  const sorted: Seen[] = [];
  while (left.length) {
    const best = Math.max(...left.map(least));
    const tied = left.filter((seen) => best - least(seen) < 1);
    const next = tied.find((seen) => seen.account.default) ?? tied[0]!;
    left.splice(left.indexOf(next), 1);
    sorted.push(next);
  }
  return sorted;
}

/** Ce qui serait perdu faute d'être utilisé avant le renouvellement. */
function urgency({ reading }: Seen, now: number) {
  let found: { value: number; window: Minutes; resetsAt: number; rest: number } | undefined;
  for (const { minutes, used, resetsAt } of known(reading)) {
    if (resetsAt === null) continue;
    const rest = 100 - used;
    const value =
      rest >= WORTH
        ? rest * (1 - (resetsAt - now) / (SOON * minutes * 60_000)) * WEIGHT[minutes]
        : 0;
    if (value > (found?.value ?? 0)) found = { value, window: minutes, resetsAt, rest };
  }
  return found;
}

/** Les comptes connectés, du plus conseillé au moins conseillé. */
export function rank(accounts: Candidate[], now: number): Advice[] {
  const seen = accounts
    .filter((account) => account.login !== "logged_out")
    .map((account) => ({ account, reading: readingOf(account.usage, now) }));
  const blocked = seen
    .flatMap((item) => {
      const limit = limitOf(item.reading, item.account.refused);
      return limit ? [{ ...item, until: limit.until }] : [];
    })
    // Une heure inconnue passe après toutes les autres.
    .sort((a, b) => (a.until ?? Number.MAX_SAFE_INTEGER) - (b.until ?? Number.MAX_SAFE_INTEGER));
  const open = seen.filter((item) => !blocked.some((other) => other.account === item.account));
  const measured = open.filter((item) => known(item.reading).length > 0);
  const comfortable = measured.filter((item) =>
    known(item.reading).every((window) => 100 - window.used >= COMFORT[window.minutes]),
  );
  const urgent = comfortable
    .flatMap((item) => {
      const pressing = urgency(item, now);
      return pressing ? [{ ...item, pressing }] : [];
    })
    .sort(
      (a, b) =>
        b.pressing.value - a.pressing.value ||
        Number(b.account.default) - Number(a.account.default),
    );
  const calm = comfortable.filter(
    (item) => !urgent.some((other) => other.account === item.account),
  );
  return [
    ...urgent.map(({ account, pressing: { window, resetsAt, rest } }): Advice => ({
      accountId: account.id,
      reason: { kind: "expiring", window, resetsAt, rest },
    })),
    ...byRoom(calm).map((item): Advice => ({
      accountId: item.account.id,
      reason: { kind: "room", rest: least(item) },
    })),
    ...byRoom(measured.filter((item) => !comfortable.includes(item))).map((item): Advice => ({
      accountId: item.account.id,
      reason: { kind: "least", rest: least(item) },
    })),
    ...open
      .filter((item) => !measured.includes(item))
      .map(({ account }): Advice => ({ accountId: account.id, reason: { kind: "unknown" } })),
    ...blocked.map(({ account, until }): Advice => ({
      accountId: account.id,
      reason: { kind: "blocked", resetsAt: until },
    })),
  ];
}

/** Le compte à conseiller parmi ceux d'un outil. Rien sans choix à faire ni donnée pour le faire. */
export function advise(accounts: Candidate[], now: number): Advice | undefined {
  const connected = accounts.filter((account) => account.login !== "logged_out");
  const informed = connected.some(
    (account) => account.refused === true || known(readingOf(account.usage, now)).length > 0,
  );
  if (connected.length < 2 || !informed) return undefined;
  const [first, ...others] = rank(connected, now);
  if (!first) return undefined;
  const only = first.reason.kind !== "blocked" && others.every((o) => o.reason.kind === "blocked");
  return { ...first, only };
}
