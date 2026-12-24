/**
 * Des vases communicants : une case ouverte, les autres fermées. La lumière passe dans la suivante,
 * la remplit, et quand elle est pleine c'est elle qui s'ouvre.
 */

/** La prochaine case : on va au bout de la ligne, puis on revient, toujours chez une voisine. */
export function onward(open: number, way: 1 | -1, count: number): { next: number; way: 1 | -1 } {
  const ahead = open + way;
  if (ahead >= 0 && ahead < count) return { next: ahead, way };
  return { next: open - way, way: way === 1 ? -1 : 1 };
}

/** Le remplissage visé par chaque case. La suivante ne monte qu'à mi-hauteur : son nom reste lisible. */
export function levels(count: number, open: number, next: number, progress: number, hinted = -1) {
  return Array.from({ length: count }, (_, index) => {
    if (index === open) return 1;
    if (index === next) return 0.14 + 0.28 * Math.min(1, progress);
    return index === hinted ? 0.2 : 0;
  });
}

/** Rapproche `value` de `goal`, au même rythme quelle que soit la cadence de l'écran. */
export const ease = (value: number, goal: number, elapsed: number, slow: number) =>
  goal + (value - goal) * Math.exp(-elapsed / slow);
