/*
 * La matière liquide de l'app. Une forme est un contour fermé de points tenus par des ressorts : ceux
 * de l'avant sont raides, ceux de l'arrière traînent. Elle s'étire donc vers sa destination, laisse
 * une queue plus fine et se rassemble, sans filtre ni bibliothèque, depuis n'importe quel instant.
 */

export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

type Point = readonly [x: number, y: number];

const ARC = 7;
const EVEN = 72;
const HEAD = 420;
const TAIL = 130;

const still = window.matchMedia("(prefers-reduced-motion: reduce)");
export const isStill = () => still.matches;

const round = (value: number) => Math.round(value * 100) / 100;

/** Points d'un rectangle arrondi, dans un ordre commun à toutes les formes. */
function outline({ x, y, width, height }: Box, radius: number): Point[] {
  const r = Math.min(radius, width / 2, height / 2);
  const corners = [
    [x + width - r, y + r, -90],
    [x + width - r, y + height - r, 0],
    [x + r, y + height - r, 90],
    [x + r, y + r, 180],
  ] as const;
  return corners.flatMap(([cx, cy, from]) =>
    Array.from({ length: ARC }, (_, index): Point => {
      const angle = ((from + (90 * index) / (ARC - 1)) * Math.PI) / 180;
      return [cx + r * Math.cos(angle), cy + r * Math.sin(angle)];
    }),
  );
}

/** Le même contour, en points également espacés : il se déforme partout, sans pli. */
function even({ x, y, width, height }: Box, radius: number): Point[] {
  const r = Math.min(radius, width / 2, height / 2);
  const arc = (Math.PI / 2) * r;
  const sides = [height - 2 * r, width - 2 * r, height - 2 * r, width - 2 * r] as const;
  const corners = [
    [x + width - r, y + r],
    [x + width - r, y + height - r],
    [x + r, y + height - r],
    [x + r, y + r],
  ] as const;
  const whole = 4 * arc + sides[0] * 2 + sides[1] * 2;
  return Array.from({ length: EVEN }, (_, index): Point => {
    let left = (whole * index) / EVEN;
    for (const [corner, [cx, cy]] of corners.entries()) {
      const angle = ((corner - 1) * Math.PI) / 2;
      const side = sides[corner] ?? 0;
      if (left <= arc) {
        const at = angle + left / (r || 1);
        return [cx + r * Math.cos(at), cy + r * Math.sin(at)];
      }
      left -= arc;
      if (left <= side) {
        const end = angle + Math.PI / 2;
        return [
          cx + r * Math.cos(end) - left * Math.sin(end),
          cy + r * Math.sin(end) + left * Math.cos(end),
        ];
      }
      left -= side;
    }
    return [x + r, y];
  });
}

/** Courbe fermée et lisse qui passe par tous les points. */
export function curve(points: readonly Point[]): string {
  const count = points.length;
  const at = (index: number) => points[(index + count) % count] ?? ([0, 0] as const);
  const slope = (index: number): Point => {
    const [ax, ay] = at(index - 1);
    const [bx, by] = at(index + 1);
    const length = Math.hypot(bx - ax, by - ay) || 1;
    return [(bx - ax) / length, (by - ay) / length];
  };
  let path = `M${at(0).map(round).join(" ")}`;
  for (let index = 0; index < count; index++) {
    const [ax, ay] = at(index);
    const [bx, by] = at(index + 1);
    const reach = Math.hypot(bx - ax, by - ay) / 3;
    const [sx, sy] = slope(index);
    const [ex, ey] = slope(index + 1);
    path += `C${[ax + sx * reach, ay + sy * reach, bx - ex * reach, by - ey * reach, bx, by]
      .map(round)
      .join(" ")}`;
  }
  return `${path}Z`;
}

/** Le même rectangle arrondi, exact, pour une forme au repos. */
export function plain({ x, y, width, height }: Box, radius: number): string {
  const r = Math.min(radius, width / 2, height / 2);
  const arc = (dx: number, dy: number) => `a${r} ${r} 0 0 1 ${dx} ${dy}`;
  return (
    `M${x + r} ${y}h${width - 2 * r}${arc(r, r)}v${height - 2 * r}${arc(-r, r)}` +
    `h${2 * r - width}${arc(-r, -r)}v${2 * r - height}${arc(r, -r)}Z`
  );
}

/** Appelle `step` à chaque image, avec le temps écoulé, tant qu'il rend vrai. */
export function animate(step: (seconds: number) => boolean): () => void {
  let last = performance.now();
  let frame = requestAnimationFrame(function next(now) {
    const seconds = Math.min((now - last) / 1000, 1 / 30);
    last = now;
    if (step(seconds)) frame = requestAnimationFrame(next);
  });
  return () => cancelAnimationFrame(frame);
}

export interface Spring {
  at: number;
  speed: number;
}

/** Avance un ressort amorti. Rend vrai s'il bouge encore. */
export function pull(
  spring: Spring,
  goal: number,
  stiffness: number,
  seconds: number,
  ease = 0.92,
): boolean {
  const steps = Math.ceil(seconds / 0.004);
  const dt = seconds / steps;
  const drag = 2 * ease * Math.sqrt(stiffness);
  for (let index = 0; index < steps; index++) {
    spring.speed += (stiffness * (goal - spring.at) - drag * spring.speed) * dt;
    spring.at += spring.speed * dt;
  }
  if (Math.abs(goal - spring.at) > 0.12 || Math.abs(spring.speed) > 4) return true;
  spring.at = goal;
  spring.speed = 0;
  return false;
}

/**
 * Une goutte lancée d'une place à l'autre : ronde en vol, étirée par sa vitesse avec une queue qui
 * s'amincit, elle ne prend sa forme définitive qu'à l'arrivée. `landed` part dès qu'elle a presque
 * atteint sa place, `ended` quand plus rien ne bouge.
 */
export function fly(
  from: Box,
  to: Box,
  radius: number,
  draw: (path: string) => void,
  { landed, ended }: { landed?: (() => void) | undefined; ended?: (() => void) | undefined },
): () => void {
  const spring = (at: number): Spring => ({ at, speed: 0 });
  const x = spring(from.x + from.width / 2);
  const y = spring(from.y + from.height / 2);
  const width = spring(from.width);
  const height = spring(from.height);
  const goal = [to.x + to.width / 2, to.y + to.height / 2] as const;
  const travel = Math.hypot(goal[0] - x.at, goal[1] - y.at) || 1;
  // Elle grandit en arrivant, mais se rassemble avant de partir.
  const pace = to.width * to.height > from.width * from.height ? 2.6 : 0.55;
  let time = 0;
  let near = false;
  return animate((seconds) => {
    time += seconds;
    const part = 1 - Math.min(1, Math.hypot(goal[0] - x.at, goal[1] - y.at) / travel);
    const size = part ** pace;
    const moving = [
      pull(x, goal[0], 260, seconds, 0.9),
      pull(y, goal[1], 260, seconds, 0.9),
      pull(width, from.width + (to.width - from.width) * size, 340, seconds, 0.72),
      pull(height, from.height + (to.height - from.height) * size, 300, seconds, 0.72),
    ].some(Boolean);
    const left = Math.hypot(goal[0] - x.at, goal[1] - y.at);
    const done = 1 - Math.min(1, left / travel);
    if (!near && left < 6 && Math.abs(to.height - height.at) < 0.05 * to.height + 2) {
      near = true;
      landed?.();
    }
    if (!moving) {
      draw(plain(to, radius));
      ended?.();
      return false;
    }
    const speed = Math.hypot(x.speed, y.speed);
    const [ux, uy] = speed > 1 ? [x.speed / speed, y.speed / speed] : [1, 0];
    const small = Math.min(width.at, height.at) / 2;
    const corner = small + (Math.min(radius, small) - small) * done ** 5;
    const box = {
      x: x.at - width.at / 2,
      y: y.at - height.at / 2,
      width: width.at,
      height: height.at,
    };
    const points = even(box, corner);
    const reach = Math.max(...points.map(([px, py]) => (px - x.at) * ux + (py - y.at) * uy)) || 1;
    const breadth =
      Math.max(...points.map(([px, py]) => Math.abs((py - y.at) * ux - (px - x.at) * uy))) || 1;
    // Une forme plus large que longue dans le sens du trajet s'étale : elle n'a pas de queue à étirer.
    const drag = Math.min(1, speed / 1600) * Math.min(1, reach / breadth) ** 1.5;
    draw(
      curve(
        points.map(([px, py], index): Point => {
          const along = (px - x.at) * ux + (py - y.at) * uy;
          const side = (py - y.at) * ux - (px - x.at) * uy;
          // La queue part du milieu de l'arrière ; les épaules la suivent moins.
          const middle = 1 - 0.75 * (side / breadth) ** 2;
          const back = middle * Math.max(0, (1 - along / reach) / 2) ** 1.5;
          const turn = (2 * Math.PI * index) / EVEN;
          const wave =
            0.05 * small * drag * (Math.sin(3 * turn + time * 13) + Math.sin(2 * turn - time * 9));
          const a = along - back * drag * Math.min(90 + 0.6 * reach, 1.7 * reach) + wave;
          const b = side * (1 - 0.7 * Math.max(0, (1 - along / reach) / 2) * drag) + wave;
          return [x.at + ux * a - uy * b, y.at + uy * a + ux * b];
        }),
      ),
    );
    return true;
  });
}

/** Une goutte qui va d'une place à l'autre. `draw` reçoit son contour à chaque image. */
export class Flow {
  private points: { x: Spring; y: Spring }[] = [];
  private stop: (() => void) | undefined;

  constructor(private readonly draw: (path: string) => void) {}

  jump(box: Box, radius: number) {
    this.stop?.();
    this.points = outline(box, radius).map(([x, y]) => ({
      x: { at: x, speed: 0 },
      y: { at: y, speed: 0 },
    }));
    this.draw(plain(box, radius));
  }

  /** Repart de l'endroit et de la vitesse du moment : un nouveau but n'attend pas la fin du premier. */
  move(box: Box, radius: number, ended?: () => void) {
    const { points } = this;
    if (points.length === 0 || isStill()) {
      this.jump(box, radius);
      ended?.();
      return;
    }
    const goals = outline(box, radius);
    const center = (of: "x" | "y") =>
      points.reduce((sum, point) => sum + point[of].at, 0) / points.length;
    const from = [center("x"), center("y")] as const;
    const to = [box.x + box.width / 2, box.y + box.height / 2] as const;
    const travel = Math.hypot(to[0] - from[0], to[1] - from[1]);
    const ux = travel > 1 ? (to[0] - from[0]) / travel : 1;
    const uy = travel > 1 ? (to[1] - from[1]) / travel : 0;
    // Rang de chaque point dans le sens du trajet : 1 à la proue, 0 à la poupe.
    const along = goals.map(([x, y]) => (x - to[0]) * ux + (y - to[1]) * uy);
    const reach = Math.max(...along) || 1;
    const stiffness = along.map((value) => TAIL + (HEAD - TAIL) * ((value / reach + 1) / 2) ** 1.4);

    this.stop?.();
    this.stop = animate((seconds) => {
      let moving = false;
      const lag = points.map((point, index) => {
        const [gx, gy] = goals[index] ?? to;
        const hold = stiffness[index] ?? TAIL;
        if (pull(point.x, gx, hold, seconds)) moving = true;
        if (pull(point.y, gy, hold, seconds)) moving = true;
        return travel > 1 ? ((gx - point.x.at) * ux + (gy - point.y.at) * uy) / travel : 0;
      });
      if (!moving) {
        this.draw(plain(box, radius));
        ended?.();
        return false;
      }
      // Ce qui traîne derrière la proue s'amincit autour de l'axe du trajet.
      const front = Math.min(...lag);
      this.draw(
        curve(
          points.map(({ x, y }, index) => {
            const thin = 0.62 * Math.min(1, Math.max(0, (lag[index] ?? 0) - front));
            const side = (x.at - to[0]) * -uy + (y.at - to[1]) * ux;
            return [x.at + uy * side * thin, y.at - ux * side * thin];
          }),
        ),
      );
      return true;
    });
  }

  end() {
    this.stop?.();
  }
}

const SLOPE = 18;

/**
 * La rive au repos ou en route : le contenu, au-delà de `edge`, s'avance de `reach` sous la ligne
 * centrée en `y`. `corner` est la place laissée au coin bas du contenu : une ligne proche du bas de la
 * fenêtre l'ouvre, et sa pente se contente de la hauteur qui reste.
 */
export function shore({
  y,
  half,
  reach,
  edge,
  floor,
  speed,
}: {
  y: number;
  half: number;
  reach: number;
  edge: number;
  floor: number;
  speed: number;
}): { path: string; corner: number } {
  const tip = Math.min(half, reach * 0.62);
  const low = Math.min(SLOPE, reach - tip);
  // Derrière la vague, la pente s'allonge.
  const pull = Math.min(46, Math.abs(speed) * 0.045);
  const above = SLOPE + (speed > 0 ? pull : pull * 0.3);
  const wanted = SLOPE + (speed < 0 ? pull : pull * 0.3);
  const room = Math.max(0, floor - y - half);
  const below = Math.min(wanted, room);
  const foot = low * Math.sqrt(Math.min(1, below / SLOPE));
  const left = edge - reach;
  return {
    path:
      `M${edge} ${y - half - above}` +
      `C${edge} ${y - half - above * 0.36} ${edge - low * 0.36} ${y - half} ${edge - low} ${y - half}` +
      `H${left + tip}` +
      `C${left + tip * 0.4} ${y - half} ${left} ${y - half + tip * 0.4} ${left} ${y - half + tip}` +
      `V${y + half - tip}` +
      `C${left} ${y + half - tip * 0.4} ${left + tip * 0.4} ${y + half} ${left + tip} ${y + half}` +
      `H${edge - foot}` +
      `C${edge - foot * 0.36} ${y + half} ${edge} ${y + half + below * 0.36} ${edge} ${y + half + below}Z`,
    // Le coin ne s'ouvre qu'à mesure que la vague gonfle.
    corner: room - below + 2 * SLOPE * (1 - low / SLOPE),
  };
}

/**
 * Deux gouttes et ce qui les relie. `joined` va de 0 (séparées) à 1 : les pointes se tendent l'une
 * vers l'autre, se touchent aux deux tiers, puis le lien s'épaissit.
 */
export function pair(left: Point, right: Point, radius: number, joined: number): string {
  const gap = right[0] - left[0];
  const touch = Math.min(1, joined / 0.66);
  const half = 3 * Math.max(0, (joined - 0.66) / 0.34);
  const spread = 0.5 + 0.42 * touch;
  const sx = radius * Math.cos(spread);
  const sy = radius * Math.sin(spread);
  const tip = radius + (gap / 2 - radius) * touch ** 1.6;
  const bend = radius * 0.95 * touch;
  const cx = sx + bend * Math.sin(spread);
  const cy = sy - bend * Math.cos(spread);
  const neck = tip - (tip - sx) * 0.62;
  const shape = (...values: (string | number)[]) =>
    values.map((value) => (typeof value === "number" ? round(value) : value)).join(" ");
  const [lx, ly] = left;
  const [rx, ry] = right;
  const r = radius;
  // Moitié gauche, de sa pointe basse à sa pointe haute, puis moitié droite dans l'autre sens.
  const west = shape(
    ...["C", lx + neck, ly + half, lx + cx, ly + cy, lx + sx, ly + sy],
    ...["A", r, r, 0, 1, 1, lx + sx, ly - sy],
    ...["C", lx + cx, ly - cy, lx + neck, ly - half, lx + tip, ly - half],
  );
  const east = shape(
    ...["C", rx - neck, ry - half, rx - cx, ry - cy, rx - sx, ry - sy],
    ...["A", r, r, 0, 1, 1, rx - sx, ry + sy],
    ...["C", rx - cx, ry + cy, rx - neck, ry + half, rx - tip, ry + half],
  );
  return touch < 1
    ? shape("M", lx + tip, ly + half, west, "Z M", rx - tip, ry - half, east, "Z")
    : shape("M", lx + tip, ly + half, west, east, "Z");
}

/** Une goutte au repos qui respire : quelques ondes lentes sur un cercle. */
export function living(cx: number, cy: number, radius: number, time: number, unrest = 1): string {
  const count = 28;
  return curve(
    Array.from({ length: count }, (_, index): Point => {
      const angle = (index / count) * 2 * Math.PI;
      const swell =
        0.045 * Math.sin(2 * angle + time * 1.7) +
        0.032 * Math.sin(3 * angle - time * 2.3) +
        0.018 * Math.sin(5 * angle + time * 3.1);
      const reach = radius * (1 + swell * unrest);
      return [cx + reach * Math.cos(angle), cy + reach * Math.sin(angle)];
    }),
  );
}

export interface Bead {
  x: number;
  y: number;
  r: number;
}

/**
 * Des gouttes enfilées de haut en bas sur un filet d'eau. Chaque goutte se resserre vers le filet, qui
 * se perd dans la suivante : un seul contour, sans filtre.
 */
export function stream(beads: readonly Bead[], half = 2.6): string {
  // Une goutte plus petite que le filet est encore dedans.
  const drops = beads.filter(({ r }) => r > half + 0.4);
  const first = drops[0];
  const last = drops.at(-1);
  if (!first || !last) return "";
  const text = (...values: (string | number)[]) =>
    values.map((value) => (typeof value === "number" ? round(value) : value)).join(" ");
  const lean = (r: number) => Math.min(0.82, (half + 0.5 * r) / r);
  /** Épaule d'une goutte, à droite (`side` 1) ou à gauche (-1), en bas (`down` 1) ou en haut (-1). */
  const shoulder = ({ x, y, r }: Bead, side: number, down: number): Point => {
    const across = lean(r);
    return [x + side * r * across, y + down * r * Math.sqrt(1 - across ** 2)];
  };
  /** Le lien entre deux gouttes, d'un côté : épaule, filet, épaule. */
  const link = (from: Bead, to: Bead, side: number, down: number) => {
    const gap = Math.max(0, Math.abs(to.y - from.y) - from.r - to.r);
    const bend = Math.min(13, gap / 2);
    const part = (bead: Bead, way: number) => {
      const [px, py] = shoulder(bead, side, way);
      const across = lean(bead.r);
      const reach = (bead.r * across - half) / Math.sqrt(1 - across ** 2);
      const edge = bead.x + side * half;
      return { px, py, edge, near: py + way * across * reach, end: bead.y + way * (bead.r + bend) };
    };
    const a = part(from, down);
    const b = part(to, -down);
    return text(
      ...["C", a.edge, a.near, a.edge, a.near, a.edge, a.end],
      ...["L", b.edge, b.end],
      ...["C", b.edge, b.near, b.edge, b.near, b.px, b.py],
    );
  };
  const arc = ({ r }: Bead, to: Point, large: 0 | 1) => text("A", r, r, 0, large, 1, ...to);
  if (drops.length === 1) {
    const { x, y, r } = first;
    return text("M", x, y - r, "A", r, r, 0, 1, 1, x, y + r, "A", r, r, 0, 1, 1, x, y - r, "Z");
  }
  const parts = [text("M", ...shoulder(first, -1, 1)), arc(first, shoulder(first, 1, 1), 1)];
  for (const [index, bead] of drops.entries()) {
    const next = drops[index + 1];
    if (!next) break;
    parts.push(link(bead, next, 1, 1));
    parts.push(
      next === last ? arc(next, shoulder(next, -1, -1), 1) : arc(next, shoulder(next, 1, 1), 0),
    );
  }
  for (let index = drops.length - 1; index > 0; index--) {
    const bead = drops[index];
    const next = drops[index - 1];
    if (!bead || !next) break;
    parts.push(link(bead, next, -1, -1));
    if (next !== first) parts.push(arc(next, shoulder(next, -1, -1), 0));
  }
  return `${parts.join(" ")}Z`;
}
