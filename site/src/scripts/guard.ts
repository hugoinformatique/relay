import { COMMON } from "./sky.ts";

/**
 * Le serveur et ce qui l'entoure. Chaque réglage change une chose qu'on voit : la porte se resserre
 * autour du fil, une peau se referme, un robot est écarté, une vague entretient l'ensemble.
 * Tout est en pixels CSS, le serveur au centre, l'axe des y vers le bas.
 */
export type Rules = { key: boolean; wall: boolean; ban: boolean; fresh: boolean };
type Kind = "password" | "port";
type Mode = "wait" | "come" | "back" | "in" | "out";

/** Des mots de passe et des ports essayés au hasard. L'angle dit d'où vient chacun. */
export const ROBOTS: readonly { word: string; kind: Kind; from: number }[] = [
  { word: "root", kind: "password", from: 226 },
  { word: "port 3306", kind: "port", from: 322 },
  { word: "port 8080", kind: "port", from: 72 },
  { word: "admin", kind: "password", from: 262 },
  { word: "port 5432", kind: "port", from: 12 },
  { word: "123456", kind: "password", from: 200 },
  { word: "port 6379", kind: "port", from: 108 },
];

/** Cinq essais ratés, et l'adresse est écartée. */
export const TRIES = 5;
/** Sans nouvelle connexion, le serveur reprend ses réglages d'avant : trois minutes, jouées en accéléré. */
export const DELAY = 180;
const PLAYED = 3.6;

const clamp = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));
const ease = (dt: number, seconds: number) => 1 - Math.exp(-dt / seconds);

export function guard(count: number) {
  const robots = ROBOTS.slice(0, count).map(({ kind, from }) => ({
    kind,
    from: (from * Math.PI) / 180,
    x: 0,
    y: 0,
    vx: 0,
    vy: 0,
    mode: "wait" as Mode,
    clock: 0,
    tries: 0,
    touching: false,
    size: 0,
    stuck: 0,
    base: 24,
    half: 24,
    dent: 0,
    dentSpeed: 0,
    dentX: 1,
    dentY: 0,
  }));
  type Robot = (typeof robots)[number];

  const rules: Rules = { key: true, wall: true, ban: true, fresh: true };
  const flat = {
    robots: new Float32Array(count * 3),
    looks: new Float32Array(count * 3),
    dents: new Float32Array(count * 3),
    beads: new Float32Array(6),
  };
  const box = { width: 400, height: 260 };
  const mac = { x: -180, y: 90, round: 11, bend: 40 };
  let radius = 150;
  let heart = 64;
  let round = 15;
  let wall = 1;
  let wallSpeed = 0;
  let door = 11;
  let cold = 0;
  let worn = 0;
  let wave = 0;
  let cut = 0;
  let trial = -1;
  let clock = 0;
  let seed = 7;

  /** Le même hasard à chaque visite : une image fixe est toujours la même. */
  const chance = () => {
    seed = (seed * 16807) % 2147483647;
    return seed / 2147483647;
  };

  const skin = () => heart + 6 + (radius - heart - 6) * wall;
  const blocked = (robot: Robot) => (robot.kind === "port" ? rules.wall : rules.key);
  /** La surface qui arrête ce robot : la peau si elle est là, sinon le serveur lui-même. */
  const surface = () => (wall > 0.3 ? skin() + round * 0.46 : heart);

  const enter = (robot: Robot) => {
    const cos = Math.cos(robot.from);
    const sin = Math.sin(robot.from);
    const reach = Math.min(
      (box.width - robot.base - round - 8) / Math.max(Math.abs(cos), 0.01),
      (box.height - round - 8) / Math.max(Math.abs(sin), 0.01),
      radius * 2.3,
    );
    Object.assign(robot, { x: cos * reach, y: sin * reach, vx: 0, vy: 0, tries: 0, mode: "come" });
  };

  const rest = () => {
    seed = 7;
    clock = 0;
    trial = -1;
    cut = 0;
    wall = rules.wall ? 1 : 0;
    wallSpeed = 0;
    door = rules.key ? 11 : 42;
    robots.forEach((robot, index) => {
      Object.assign(robot, { mode: "wait", clock: index * 0.24, size: 0, stuck: 0, tries: 0 });
      Object.assign(robot, { dent: 0, dentSpeed: 0, half: robot.base, touching: false });
    });
  };

  const move = (robot: Robot, dt: number) => {
    const solid = blocked(robot);
    robot.clock -= dt;

    if (robot.mode === "wait") {
      robot.size += (0 - robot.size) * ease(dt, 0.12);
      if (robot.clock <= 0) enter(robot);
      return;
    }
    const gone = robot.mode === "out";
    robot.size += ((gone ? 0 : 1) - robot.size) * ease(dt, gone ? 0.42 : 0.16);
    if (gone && robot.size < 0.04) {
      robot.mode = "wait";
      // Une adresse écartée ne revient pas de sitôt ; les autres robots, eux, reviennent.
      robot.clock = 6 + chance() * 4;
      return;
    }

    // Le point de la goutte le plus proche du serveur : elle est plus large que haute.
    const nearX = clamp(0, robot.x - robot.half, robot.x + robot.half);
    const far = Math.max(Math.hypot(nearX, robot.y), 0.001);
    const outX = nearX / far;
    const outY = robot.y / far;

    if (robot.mode === "in") {
      if (solid) {
        // Le réglage vient d'être posé : dehors.
        const away = Math.max(Math.hypot(robot.x, robot.y), 0.001);
        const throwAt = radius * 3.1;
        robot.vx = (robot.x / away) * throwAt;
        robot.vy = (robot.y / away) * throwAt;
        robot.mode = "back";
        robot.clock = 0.9 + chance() * 0.5;
      } else {
        // Il insiste : il tremble contre le serveur et y laisse sa tache.
        const hold = heart + round * 0.3 - far;
        robot.vx += outX * hold * 160 * dt + (chance() - 0.5) * 900 * dt;
        robot.vy += outY * hold * 160 * dt + (chance() - 0.5) * 900 * dt;
        robot.vx *= Math.exp(-7 * dt);
        robot.vy *= Math.exp(-7 * dt);
      }
    }
    robot.stuck +=
      ((robot.mode === "in" ? 1 : 0) - robot.stuck) * ease(dt, robot.mode === "in" ? 0.35 : 0.14);

    if (robot.mode === "come") {
      let toX = 0;
      let toY = 0;
      if (!solid && robot.kind === "password" && wall > 0.5) {
        // La peau est là mais la porte est grande ouverte : il fait le tour et entre par là.
        const facing = robot.x < 0 && Math.abs(robot.y + 22) < 14;
        toX = facing ? 0 : -skin() - robot.half - 26;
        toY = -22;
      }
      const dx = toX - robot.x;
      const dy = toY - robot.y;
      const length = Math.max(Math.hypot(dx, dy), 1);
      robot.vx += ((dx / length) * 190 - robot.vx) * ease(dt, 0.32);
      robot.vy += ((dy / length) * 190 - robot.vy) * ease(dt, 0.32);
      if (!solid && far < heart + round * 0.6) robot.mode = "in";
    } else if (robot.mode === "back" || gone) {
      robot.vx *= Math.exp(-(gone ? 0.6 : 2.1) * dt);
      robot.vy *= Math.exp(-(gone ? 0.6 : 2.1) * dt);
      if (!gone && robot.clock <= 0) robot.mode = "come";
    }

    // La peau plie comme un trampoline, puis rend l'élan.
    const depth = solid && robot.mode !== "in" ? surface() + round - far : 0;
    const deep = depth > 44;
    if (depth > 0 && !deep && !gone) {
      robot.vx += outX * depth * 190 * dt;
      robot.vy += outY * depth * 190 * dt;
      robot.touching = true;
      robot.dentX = outX;
      robot.dentY = outY;
    } else if (deep) {
      // Pris à l'intérieur quand la peau se referme : elle le pousse dehors.
      robot.vx += outX * 2600 * dt;
      robot.vy += outY * 2600 * dt;
      robot.mode = gone ? "out" : "back";
      robot.clock = 0.8;
    } else if (robot.touching && depth < 0) {
      robot.touching = false;
      const side = (chance() - 0.5) * 90;
      robot.vx += -outY * side;
      robot.vy += outX * side;
      robot.mode = "back";
      robot.clock = 0.55 + chance() * 0.7;
      if (robot.kind === "password" && rules.ban && ++robot.tries >= TRIES) {
        robot.mode = "out";
        robot.vx += outX * 260;
        robot.vy += outY * 260;
      }
    }
    const push = depth > 0 && !deep ? depth : 0;
    robot.dentSpeed +=
      ((push - robot.dent) * (push ? 1400 : 300) - robot.dentSpeed * (push ? 60 : 9)) * dt;
    robot.dent += robot.dentSpeed * dt;

    // Il garde son côté et reste dans le cadre.
    if (robot.mode !== "in" && !gone) {
      const reach = Math.hypot(robot.x, robot.y);
      const home = !(robot.kind === "password" && !solid && wall > 0.5);
      if (home) {
        robot.vx += (Math.cos(robot.from) * reach - robot.x) * 2.4 * dt;
        robot.vy += (Math.sin(robot.from) * reach - robot.y) * 2.4 * dt;
      }
      const overX = Math.abs(robot.x) + robot.half + round + 4 - box.width;
      const overY = Math.abs(robot.y) + round + 4 - box.height;
      // Le bord du cadre est mou, mais ne laisse rien sortir.
      if (overX > -24) robot.vx -= (Math.sign(robot.x) * (overX + 24) * 140 + robot.vx * 11) * dt;
      if (overY > -24) robot.vy -= (Math.sign(robot.y) * (overY + 24) * 140 + robot.vy * 11) * dt;
    }
    robot.half += (robot.base + (robot.tries && rules.ban ? 11 : 0) - robot.half) * ease(dt, 0.12);
    robot.x += robot.vx * dt;
    robot.y += robot.vy * dt;
  };

  /** Deux gouttes ne se recouvrent pas : leurs mots resteraient illisibles. */
  const part = (dt: number) => {
    for (let one = 0; one < count; one++) {
      for (let two = one + 1; two < count; two++) {
        const [a, b] = [robots[one], robots[two]];
        if (a.size < 0.2 || b.size < 0.2) continue;
        const dx = (a.x - b.x) / (a.half + b.half + 2 * round + 8);
        const dy = (a.y - b.y) / (2 * round + 10);
        const near = Math.hypot(dx, dy);
        if (near >= 1) continue;
        const force = ((1 - near) * 1500 * dt) / Math.max(near, 0.05);
        a.vx += dx * force;
        a.vy += dy * force;
        b.vx -= dx * force;
        b.vy -= dy * force;
      }
    }
  };

  /** Où en est la lumière sur le fil : du Mac vers le haut, un coude, puis droit au serveur. */
  const along = (share: number) => {
    const rise = mac.y - mac.bend;
    const turn = (Math.PI / 2) * mac.bend;
    const run = -mac.x - mac.bend - heart;
    let left = share * (rise + turn + run);
    if (left < rise) return [mac.x, mac.y - left];
    left -= rise;
    if (left < turn) {
      const angle = left / mac.bend;
      return [mac.x + mac.bend * (1 - Math.cos(angle)), mac.bend * (1 - Math.sin(angle))];
    }
    return [mac.x + mac.bend + left - turn, 0];
  };

  const write = () => {
    robots.forEach((robot, index) => {
      const at = index * 3;
      flat.robots.set([robot.x, robot.y, robot.half * robot.size], at);
      flat.looks.set(
        [robot.mode === "wait" && robot.size < 0.04 ? 0 : round * robot.size, robot.stuck, 0],
        at,
      );
      flat.dents.set([robot.dentX, robot.dentY, robot.dent], at);
    });
    for (const [index, lag] of [0, 0.5].entries()) {
      const share = (clock * 0.32 + lag) % 1;
      const [x, y] = along(share);
      const open = Math.hypot(x, y) > cutAt() + 6 ? 1 : 0;
      const swell = Math.sin(Math.PI * clamp(share * 1.04, 0, 1));
      flat.beads.set([x, y, open * swell * round * 0.5], index * 3);
    }
  };
  const cutAt = () => cut * (Math.max(skin(), heart + 20) + 24);

  const flow = (elapsed: number) => {
    // Un ressort raide demande de petits pas, même quand le navigateur en saute.
    let left = Math.min(elapsed, 0.1);
    while (left > 0.0001) {
      const dt = Math.min(left, 1 / 120);
      left -= dt;
      clock += dt;
      wallSpeed += (((rules.wall ? 1 : 0) - wall) * 130 - wallSpeed * 13) * dt;
      wall += wallSpeed * dt;
      door += ((rules.key ? 11 : 42) - door) * ease(dt, 0.16);
      worn += ((rules.fresh ? 0 : 1) - worn) * ease(dt, 0.5);
      wave = rules.fresh ? (wave + dt / 4.4) % 1 : 0;
      if (trial >= 0) {
        trial += dt;
        if (trial > PLAYED) trial = -1;
      }
      cut += ((trial >= 0 ? 1 : 0) - cut) * ease(dt, trial >= 0 ? 0.1 : 0.2);
      part(dt);
      for (const robot of robots) move(robot, dt);
      const inside = robots.reduce((sum, robot) => sum + robot.stuck, 0) / count;
      cold += (inside - cold) * ease(dt, 0.3);
    }
    write();
  };

  rest();
  write();
  return {
    rules,
    robots,
    positions: flat.robots,
    looks: flat.looks,
    dents: flat.dents,
    beads: flat.beads,
    mac,
    rest,
    flow,
    /** Le Mac n'arrive plus à entrer : le serveur attend, puis reprend ses réglages d'avant. */
    lock: () => (trial = 0),
    /** Les secondes qui restent avant le retour en arrière, ou rien si le Mac est relié. */
    left: () =>
      trial < 0 ? undefined : Math.ceil(DELAY * (1 - Math.min(1, trial / (PLAYED - 0.3)))),
    /** `width` et `height` : la moitié du cadre. `halves` : la demi-largeur de chaque mot. */
    fit(width: number, height: number, halves: readonly number[]) {
      box.width = width;
      box.height = height;
      radius = clamp(Math.min(width * 0.56, height * 0.62), 84, 168);
      heart = radius * 0.46;
      round = width < 240 ? 13 : 15;
      mac.x = -Math.min(width - 40, radius * 1.95);
      mac.y = Math.min(height - 54, radius * 0.95);
      mac.bend = Math.min(40, mac.y - 8);
      robots.forEach((robot, index) => (robot.base = halves[index] ?? robot.base));
    },
    /** Ce que le dessin a besoin de savoir, en pixels CSS. */
    look: () => ({
      ring: [skin(), round * 0.46, door, clamp(wall, 0, 1)],
      heart: [heart, cold, worn, Math.min(1, wave * 2.6)],
      mac: [mac.x, mac.y, mac.round, mac.bend],
      line: [3.6, cutAt()],
    }),
  };
}

/** Le dessin : une seule matière, chaude pour ce qui est à vous, froide pour le reste. */
export const guardShader = (count: number) => `#version 300 es
${COMMON}
uniform float zoom;
uniform vec2 centre;
uniform vec4 ring;
uniform vec4 heart;
uniform vec4 mac;
uniform vec2 line;
uniform vec3 robots[${count}];
uniform vec3 looks[${count}];
uniform vec3 dents[${count}];
uniform vec3 beads[2];
out vec4 ink;

float fuse(float a, float b, float k) {
  float h = max(k - abs(a - b), 0.0) / k;
  return min(a, b) - h * h * k * 0.25;
}
float carve(float a, float b, float k) { return -fuse(-a, -b, k); }
float thread(vec2 p) {
  float turn = mac.x + mac.w;
  if (p.x > turn) return length(vec2(max(p.x, 0.0), p.y));
  if (p.y > mac.w) return length(vec2(p.x - mac.x, max(p.y - mac.y, 0.0)));
  return abs(length(p - vec2(turn, mac.w)) - mac.w);
}
float cover(float d) { return smoothstep(0.7, -0.7, d * zoom); }
void over(vec3 color, float alpha) { ink = vec4(color, 1.0) * alpha + ink * (1.0 - alpha); }
/** La lumière vient d'en haut à gauche. */
float lit(float d) { return dot(normalize(vec2(dFdx(d), dFdy(d)) + 1e-5), vec2(-0.45, 0.89)); }

void main() {
  vec2 p = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y) / zoom - centre;
  float r = length(p);
  vec2 dir = p / max(r, 0.001);

  float dent = 0.0;
  for (int i = 0; i < ${count}; i++) dent += dents[i].z * exp((dot(dir, dents[i].xy) - 1.0) * ring.x * ring.x / 900.0);
  float swell = noise(dir * 1.7 + time * 0.22);
  float skin = ring.x - dent * ring.w + swell * 3.0 * ring.w;
  float body = r - heart.x + dent * (1.0 - ring.w) * 0.45 + swell * 1.4 + heart.z * noise(dir * 4.0 + time * 0.7) * 3.0;

  float hole = length(p - mac.xy);
  float wire = carve(carve(thread(p) - line.x, line.y - r, 6.0), mac.z - hole, 3.0);
  float warm = fuse(body, wire, 18.0);
  warm = fuse(warm, abs(hole - mac.z) - 3.8, 8.0);
  for (int i = 0; i < 2; i++) if (beads[i].z > 0.5) warm = fuse(warm, length(p - beads[i].xy) - beads[i].z, 12.0);

  float foe = 1e3, stain = 0.0;
  for (int i = 0; i < ${count}; i++) {
    if (looks[i].x < 0.5) continue;
    vec2 q = p - robots[i].xy;
    float d = length(vec2(max(abs(q.x) - robots[i].z, 0.0), q.y)) - looks[i].x;
    warm = mix(warm, fuse(warm, d + 2.0, 26.0), looks[i].y);
    stain += looks[i].y * exp(-max(d, 0.0) * max(d, 0.0) / (heart.x * heart.x * 0.16));
    foe = fuse(foe, d, 9.0);
  }

  ink = vec4(0.0);
  float glow = exp(-max(r - heart.x, 0.0) / (heart.x * 0.8)) * (1.0 - 0.7 * heart.y);
  over(vec3(0.79, 0.61, 0.47), glow * 0.3);

  // La peau : du verre, éclairé par le dessus, qui s'allume là où on la frappe.
  over(vec3(0.55, 0.72, 0.80), smoothstep(skin, skin - 46.0, r) * 0.07 * ring.w);
  float shell = abs(r - skin) - ring.y;
  if (p.x < 0.0) shell = carve(shell, ring.z - abs(p.y), 10.0);
  float slope = lit(shell);
  float rim = smoothstep(-ring.y, 0.0, shell);
  float reach = mix(heart.x, skin, heart.w);
  float tide = (1.0 - heart.w) * step(0.001, heart.w);
  over(vec3(0.94, 0.83, 0.73), exp(-pow((r - reach) / 11.0, 2.0)) * tide * 0.6);
  over(
    mix(vec3(0.62, 0.77, 0.85), vec3(0.96, 0.90, 0.85), clamp(dent / 14.0, 0.0, 1.0)),
    cover(shell) * ring.w * clamp(0.3 + rim * (0.6 * max(slope, 0.0) + 0.22 * max(-slope, 0.0)) + max(dent, 0.0) * 0.035, 0.0, 1.0)
  );

  // Une lampe : claire au cœur, ambrée au bord. Les taches n'atteignent pas le nom, au centre.
  vec2 lamp = p / heart.x + vec2(0.16, 0.2);
  float level = 1.0 - 0.3 * smoothstep(0.35, 1.25, length(lamp)) + silk(p / heart.x * 0.55) * 0.05;
  level = mix(level, 0.95, smoothstep(heart.x * 0.95, heart.x * 1.35, r));
  level -= min(stain, 1.0) * 0.55 * smoothstep(0.35, 0.95, r / heart.x) + heart.y * 0.1;
  over(light(level), cover(warm));

  float bright = lit(foe);
  float side = smoothstep(-8.0, 0.0, foe);
  over(vec3(0.19, 0.35, 0.42) + side * (0.26 * max(bright, 0.0) + 0.07 * max(-bright, 0.0)), cover(foe));
}`;
