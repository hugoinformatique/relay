/**
 * La matière commune de la ligne des fonctions et du mur de logos : des cases arrondies qui se fondent par un col.
 * Tous les tracés tournent dans le même sens, pour s'unir sans trou quand ils se recouvrent.
 */
export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

const n = (value: number) => Math.round(value * 100) / 100;

/** Une case et ses quatre arrondis : haut gauche, haut droit, bas droit, bas gauche. */
export function body(
  { x, y, width, height }: Box,
  [tl, tr, br, bl]: readonly [number, number, number, number],
) {
  const right = x + width;
  const bottom = y + height;
  return [
    `M${n(x + tl)} ${n(y)}H${n(right - tr)}`,
    `A${n(tr)} ${n(tr)} 0 0 1 ${n(right)} ${n(y + tr)}V${n(bottom - br)}`,
    `A${n(br)} ${n(br)} 0 0 1 ${n(right - br)} ${n(bottom)}H${n(x + bl)}`,
    `A${n(bl)} ${n(bl)} 0 0 1 ${n(x)} ${n(bottom - bl)}V${n(y + tl)}`,
    `A${n(tl)} ${n(tl)} 0 0 1 ${n(x + tl)} ${n(y)}Z`,
  ].join("");
}

/**
 * Le col entre deux cases opposées d'un croisement de centre (x, y).
 * Ses flancs suivent les arrondis `round` des deux autres cases, à distance constante `gap`.
 */
export function neck(x: number, y: number, gap: number, round: number, falling: boolean) {
  const side = gap + 2 * round;
  const far = round + gap;
  const at = (dx: number, dy: number) => `${n(x - side / 2 + dx)} ${n(y - side / 2 + dy)}`;
  const arc = `A${n(far)} ${n(far)} 0 0 0 `;
  return falling
    ? `M${at(0, 0)}L${at(round, 0)}${arc}${at(side, far)}L${at(side, side)}L${at(far, side)}${arc}${at(0, round)}Z`
    : `M${at(side, 0)}L${at(side, round)}${arc}${at(round, side)}L${at(0, side)}L${at(0, far)}${arc}${at(far, 0)}Z`;
}

/** L'épaisseur du col en son milieu. */
export const thickness = (gap: number, round: number) =>
  Math.SQRT2 * (gap + 2 * round) - 2 * (round + gap);

/**
 * Le col entre deux cases voisines, `one` puis `two`, côte à côte ou empilées (`stacked`).
 * `at` : son centre le long du bord commun ; `thick` : son épaisseur au plus mince. Il naît d'un filet.
 */
export function bridge(one: Box, two: Box, at: number, thick: number, stacked: boolean) {
  if (thick < 1) return "";
  const from = stacked ? one.y + one.height : one.x + one.width;
  const to = stacked ? two.y : two.x;
  const round = (to - from) / 2;
  const [low, high] = [at - thick / 2 - round, at + thick / 2 + round];
  const arc = `A${n(round)} ${n(round)} 0 0 0 `;
  // Un pixel de recouvrement de chaque côté : aucun joint visible.
  return stacked
    ? `M${n(low)} ${n(from - 1)}H${n(high)}V${n(from)}${arc}${n(high)} ${n(to)}V${n(to + 1)}H${n(low)}V${n(to)}${arc}${n(low)} ${n(from)}Z`
    : `M${n(from - 1)} ${n(low)}H${n(from)}${arc}${n(to)} ${n(low)}H${n(to + 1)}V${n(high)}H${n(to)}${arc}${n(from)} ${n(high)}H${n(from - 1)}Z`;
}

/** Le mur : une case sur deux appartient à la nappe, les autres sont des ronds posés dans ses creux. */
export function weave(columns: number, rows: number, size: number, gap: number) {
  const step = size + gap;
  const round = size / 2;
  const net: string[] = [];
  const drops: { x: number; y: number }[] = [];
  for (let row = 0; row < rows; row++) {
    for (let column = 0; column < columns; column++) {
      const even = (row + column) % 2 === 0;
      if (even) {
        net.push(
          body({ x: column * step, y: row * step, width: size, height: size }, [
            round,
            round,
            round,
            round,
          ]),
        );
      } else {
        drops.push({ x: column * step + round, y: row * step + round });
      }
      if (row < rows - 1 && column < columns - 1) {
        net.push(neck((column + 1) * step - gap / 2, (row + 1) * step - gap / 2, gap, round, even));
      }
    }
  }
  return {
    width: columns * step - gap,
    height: rows * step - gap,
    net: net.join(""),
    drops,
  };
}
