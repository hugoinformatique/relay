/**
 * La matière commune du bento et du mur de logos : des cases arrondies qui se fondent en diagonale.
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
 * Entre deux cases empilées, un passage contre le bord gauche ou droit : la fente qui reste a un bout rond.
 * En changeant de bord à chaque case, la pile devient un serpentin.
 */
export function passage(above: Box, below: Box, share: number, onLeft: boolean) {
  const top = above.y + above.height;
  const bottom = below.y;
  const round = (bottom - top) / 2;
  const right = above.x + above.width;
  const arc = `A${n(round)} ${n(round)} 0 0 0 `;
  if (onLeft) {
    const end = above.x + above.width * share;
    return `M${n(above.x)} ${n(top - 1)}H${n(end)}V${n(top)}${arc}${n(end)} ${n(bottom)}V${n(bottom + 1)}H${n(above.x)}Z`;
  }
  const end = right - above.width * share;
  return `M${n(end)} ${n(top - 1)}H${n(right)}V${n(bottom + 1)}H${n(end)}V${n(bottom)}${arc}${n(end)} ${n(top)}Z`;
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
