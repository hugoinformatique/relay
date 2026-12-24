/**
 * Le mur de logos à l'état liquide : chaque case dérive, respire et ballotte au défilement.
 * Les ronds flottent, la nappe se referme autour d'eux en gardant toujours le même écart.
 */
export type Touch = { x: number; y: number; on: boolean };

/**
 * Marge autour du mur, dans son unité (une case en fait 100) : la place de déborder sans être coupé.
 * Au-delà de 18, le canevas serait plus large que la page entre 500 et 640 px.
 */
export const MARGIN = 18;
/** Débattement maximal d'une case, toutes causes réunies. */
export const REACH = 14;

const soft = (value: number, limit: number) => limit * Math.tanh(value / limit);

export function pool(columns: number, rows: number, size: number, gap: number) {
  const step = size + gap;
  const count = columns * rows;
  /** x, y, rayon : tels quels pour le shader. */
  const cells = new Float32Array(count * 3);
  /** Les croisements, là où la nappe passe d'une case à l'autre en diagonale. */
  const knots = new Float32Array((columns - 1) * (rows - 1) * 3);
  /** Où le ressort voudrait aller, et l'écart affiché, retenu en douceur avant REACH. */
  const spring = new Float32Array(count * 2);
  const offset = new Float32Array(count * 2);
  const speed = new Float32Array(count * 2);
  let press = 0;
  let life = 0;

  const place = () => {
    for (let index = 0; index < count; index++) {
      const column = index % columns;
      const row = Math.floor(index / columns);
      cells[index * 3] = column * step + size / 2 + offset[index * 2];
      cells[index * 3 + 1] = row * step + size / 2 + offset[index * 2 + 1];
    }
    for (let row = 0, at = 0; row < rows - 1; row++) {
      for (let column = 0; column < columns - 1; column++, at += 3) {
        // Le milieu des deux cases de la nappe : le col suit ceux qu'il relie.
        const even = (row + column) % 2 === 0;
        const one = (row * columns + column + (even ? 0 : 1)) * 3;
        const two = ((row + 1) * columns + column + (even ? 1 : 0)) * 3;
        knots[at] = (cells[one] + cells[two]) / 2;
        knots[at + 1] = (cells[one + 1] + cells[two + 1]) / 2;
        knots[at + 2] = size * 0.28;
      }
    }
  };

  const rest = () => {
    spring.fill(0);
    offset.fill(0);
    speed.fill(0);
    press = 0;
    life = 0;
    for (let index = 0; index < count; index++) cells[index * 3 + 2] = size / 2;
    place();
  };

  /** `scroll` : vitesse du défilement, en unités du mur par seconde. */
  const flow = (elapsed: number, time: number, scroll: number, touch: Touch) => {
    const dt = Math.min(elapsed, 1 / 20);
    life = Math.min(1, life + dt / 1.6);
    // Le doigt appuie vite et la matière revient lentement : une simple touche se voit.
    press += ((touch.on ? 1 : 0) - press) * (1 - Math.exp(-dt / (touch.on ? 0.06 : 0.42)));
    const drag = soft(scroll * 0.0034, 10);

    for (let index = 0; index < count; index++) {
      const column = index % columns;
      const row = Math.floor(index / columns);
      const drop = (row + column) % 2 === 1;
      const loose = drop ? 1 : 0.42;
      const own = (index * 0.618) % 1;

      // Deux houles qui se croisent : les voisins bougent ensemble, jamais à l'identique.
      const wave = life * loose * 5;
      let x =
        wave *
        (Math.sin(time * 0.95 + column * 0.9 + row * 0.5) + 0.6 * Math.sin(time * 0.6 - row * 1.1));
      let y =
        wave *
        (Math.cos(time * 0.8 - column * 0.6 + row * 0.8) +
          0.6 * Math.sin(time * 0.55 + column * 1.3));
      y += drag * loose * (0.75 + own * 0.5);

      // Sous le doigt ou le pointeur, la case gonfle et ses voisines lui font de la place.
      const dx = (column * step + size / 2 - touch.x) / step;
      const dy = (row * step + size / 2 - touch.y) / step;
      const near = dx * dx + dy * dy;
      const away = press * 9 * Math.sqrt(near) * Math.exp(1 - near);
      x += dx * away;
      y += dy * away;

      // Un ressort peu amorti, un peu différent pour chacun : la matière tremble puis se pose.
      const stiff = 42 * (0.8 + own * 0.5);
      const damp = 0.9 * Math.sqrt(stiff);
      const at = index * 2;
      speed[at] += ((x - spring[at]) * stiff - speed[at] * damp) * dt;
      speed[at + 1] += ((y - spring[at + 1]) * stiff - speed[at + 1] * damp) * dt;
      for (const axis of [at, at + 1]) {
        spring[axis] += speed[axis] * dt;
        offset[axis] = soft(spring[axis], REACH);
      }

      const breath = life * 1.6 * Math.sin(time * 1.1 + own * 6.283);
      cells[index * 3 + 2] = size / 2 + (drop ? breath + press * 6 * Math.exp(-near * 3) : 0);
    }
    place();
    return life;
  };

  rest();
  return {
    columns,
    rows,
    width: columns * step - gap,
    height: rows * step - gap,
    cells,
    knots,
    offset,
    rest,
    flow,
  };
}

/** Mêmes formes et mêmes couleurs que le mur en SVG, qui reste dessous et prend le relais sans WebGL 2. */
export const WALL = `#version 300 es
precision highp float;
uniform vec2 size;
uniform float time;
uniform float life;
uniform vec4 wall; // colonnes, rangées, unités par pixel, marge
uniform vec3 cells[55];
uniform vec3 knots[40];
out vec4 color;

float melt(float a, float b, float k) {
  float h = max(k - abs(a - b), 0.0) / k;
  return min(a, b) - h * h * k * 0.25;
}

/** Dégradé droit au repos, comme en SVG ; adouci ensuite, pour qu'aucune arête ne se voie bouger. */
float slope(float t, float from, float to) {
  float x = clamp((t - from) / (to - from), 0.0, 1.0);
  return mix(x, x * x * (3.0 - 2.0 * x), life);
}

void main() {
  vec2 p = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y) * wall.z - wall.w;
  ivec2 grid = ivec2(wall.xy);
  ivec2 here = ivec2(floor((p + 4.0) / 108.0));
  float net = 1e3;
  float drop = 1e3;

  for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
    ivec2 at = here + ivec2(i, j);
    if (at.x < 0 || at.y < 0 || at.x >= grid.x || at.y >= grid.y) continue;
    int id = at.y * grid.x + at.x;
    vec3 cell = cells[id];
    vec2 q = p - cell.xy;
    float far = length(q);
    if ((at.x + at.y) % 2 == 0) {
      // La nappe pousse vers ses voisins, jamais hors du mur : ce sont les ronds qui la creusent.
      vec2 inward = vec2(equal(at, ivec2(0))) - vec2(equal(at, grid - 1));
      float grow = life * (inward == vec2(0) ? 16.0 : 8.0);
      net = min(net, length(q - inward * grow) - cell.z - grow);
    } else {
      // Une goutte n'est jamais tout à fait ronde : son ovale tourne lentement.
      float turn = float(id) * 2.4 + time * 0.45;
      float along = dot(q / max(far, 1.0), vec2(cos(turn), sin(turn)));
      drop = min(drop, far - cell.z - life * 1.9 * (2.0 * along * along - 1.0));
    }
  }
  for (int j = -1; j <= 0; j++) for (int i = -1; i <= 0; i++) {
    ivec2 at = here + ivec2(i, j);
    if (at.x < 0 || at.y < 0 || at.x >= grid.x - 1 || at.y >= grid.y - 1) continue;
    vec3 knot = knots[at.y * (grid.x - 1) + at.x];
    net = melt(net, length(p - knot.xy) - knot.z, 34.0);
  }
  // Et ses pointes s'arrondissent, comme celles d'un liquide.
  net = -melt(-net, drop - 8.0, 1.0 + life * 15.0);

  vec2 uv = p / (wall.xy * 108.0 - 8.0);
  float t = (uv.x + uv.y) * 0.5;
  // Le couchant coule dans la nappe.
  t += life * (0.10 * sin(time * 0.45 + p.x * 0.006 - p.y * 0.004) + 0.07 * sin(time * 0.33 + p.y * 0.009));
  vec3 tint = mix(vec3(0.765, 0.835, 0.871), vec3(0.894, 0.863, 0.835), slope(t, 0.0, 0.45));
  tint = mix(tint, vec3(0.941, 0.827, 0.729), slope(t, 0.45, 0.75));
  tint = mix(tint, vec3(0.886, 0.718, 0.576), slope(t, 0.75, 1.0));

  tint += (fract(sin(dot(gl_FragCoord.xy, vec2(12.99, 78.23))) * 43758.5) - 0.5) / 255.0;

  float a = clamp(0.5 - net / wall.z, 0.0, 1.0);
  float b = clamp(0.5 - drop / wall.z, 0.0, 1.0);
  color = vec4(tint * a + vec3(0.973, 0.984, 0.988) * b, a + b);
}`;
