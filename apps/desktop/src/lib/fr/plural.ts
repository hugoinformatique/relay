/** Accorde un nom : en français, 0 et 1 sont au singulier. */
export function plural(count: number, one: string, many: string): string {
  return `${count.toLocaleString("fr-FR")} ${Math.abs(count) < 2 ? one : many}`;
}
