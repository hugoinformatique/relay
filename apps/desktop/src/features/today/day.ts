import { isoDay } from "@/features/routines/rhythm";

const long = new Intl.DateTimeFormat("fr-FR", { weekday: "long", month: "long" });

/** Midi : un changement d'heure ne fait pas sauter de jour. */
const noon = (day: string) => new Date(`${day}T12:00`);

export function shift(day: string, step: number): string {
  const date = noon(day);
  date.setDate(date.getDate() + step);
  return isoDay(date.getTime());
}

/** « Samedi 26 décembre », avec l'année quand ce n'est pas celle en cours. */
export function dayTitle(day: string, now = Date.now()): string {
  const date = noon(day);
  const parts = Object.fromEntries(long.formatToParts(date).map((part) => [part.type, part.value]));
  const name = parts.weekday ?? "";
  const number = date.getDate() === 1 ? "1er" : date.getDate();
  const year = date.getFullYear() === new Date(now).getFullYear() ? "" : ` ${date.getFullYear()}`;
  return `${name.charAt(0).toUpperCase()}${name.slice(1)} ${number} ${parts.month}${year}`;
}
