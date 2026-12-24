import { useEffect, useState } from "react";
import type { Schemas } from "@/lib/api";

export type Tokens = Schemas["TokenUsage"];
export type AccountUsage = Schemas["AccountUsage"];

export const ZERO: Tokens = { input: 0, output: 0, cache_read: 0, cache_write: 0 };

export const add = (a: Tokens, b: Tokens): Tokens => ({
  input: a.input + b.input,
  output: a.output + b.output,
  cache_read: a.cache_read + b.cache_read,
  cache_write: a.cache_write + b.cache_write,
});

export const weight = (tokens: Tokens) =>
  tokens.input + tokens.output + tokens.cache_read + tokens.cache_write;

const iso = (date: Date) =>
  [date.getFullYear(), date.getMonth() + 1, date.getDate()]
    .map((part) => String(part).padStart(2, "0"))
    .join("-");

/** `AAAA-MM-JJ` à midi : un changement d'heure ne décale pas le jour. */
export function parseDay(date: string): Date {
  const [year = 0, month = 1, day = 1] = date.split("-").map(Number);
  return new Date(year, month - 1, day, 12);
}

/**
 * Les `length` derniers jours, du plus ancien au plus récent. Les dates viennent au fuseau du
 * serveur : s'il est en avance sur ce Mac, c'est son dernier jour qui ferme la période.
 */
export function lastDays(length: number, accounts: AccountUsage[], now: number): string[] {
  const dates = accounts.flatMap((account) => account.daily.map((entry) => entry.date));
  const end = parseDay([iso(new Date(now)), ...dates].sort().at(-1) ?? iso(new Date(now)));
  return Array.from({ length }, (_, index) => {
    const date = new Date(end);
    date.setDate(end.getDate() - (length - 1 - index));
    return iso(date);
  });
}

/** Total d'un compte ou d'un projet sur les jours donnés. `null` : rien de relevé, ce qui n'est pas zéro. */
export function totalOf(account: Pick<AccountUsage, "daily">, days: Set<string>): Tokens | null {
  const entries = account.daily.filter((entry) => days.has(entry.date));
  return entries.length ? entries.reduce((sum, entry) => add(sum, entry.tokens), ZERO) : null;
}

export type Level = "normal" | "near" | "critical" | "reached";

/** Sur la valeur arrondie : la couleur ne doit pas contredire le chiffre affiché. */
export function level(percent: number): Level {
  const shown = Math.round(percent);
  if (shown >= 100) return "reached";
  if (shown >= 95) return "critical";
  return shown >= 80 ? "near" : "normal";
}

/** Heure courante, rafraîchie pour que les échéances et les anciennetés restent justes. */
export function useNow(every = 30_000): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), every);
    return () => clearInterval(timer);
  }, [every]);
  return now;
}
