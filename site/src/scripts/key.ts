/**
 * La clé du serveur : une clé de métal, taillée d'une entaille par protection. Elle est dessinée par un shader
 * (une forme pleine, sans modèle ni bibliothèque) ; sans WebGL 2, une image d'elle reste affichée.
 */
import { COMMON, sky } from "./sky.ts";

/** Où tombent les quatre entailles le long de la lame, et leur profondeur. Une unité vaut un centimètre. */
const FIRST = 0.66;
const STEP = 0.57;
const DEPTH = [0.3, 0.43, 0.22, 0.37];
const BLADE = 0.43;
/** De la pointe au bout de l'anneau. */
const LONG = 5.5;

const KEY = `#version 300 es
${COMMON}
uniform vec4 frame;     // milieu de la clé (x, y), son unité et son inclinaison sur la page
uniform vec4 cut;       // chaque entaille, de 0 (métal plein) à 1 (taillée)
uniform vec4 drop;      // le métal qui s'en détache, de 0 à 1
uniform vec3 drops[4];  // où il est, et sa taille
uniform vec4 heat;      // la chaleur qui reste dans l'entaille
uniform vec4 pose;      // roulis, lacet, glissement, reflet
out vec4 ink;

const float BLADE = ${BLADE};
const vec4 DEPTH = vec4(${DEPTH.join(", ")});
const vec2 HEAD = vec2(4.28, 0.0);
const vec2 HOLE = vec2(5.02, 0.0);

float smin(float a, float b, float k) {
  float h = max(k - abs(a - b), 0.0) / k;
  return min(a, b) - h * h * h * k / 6.0;
}
float smax(float a, float b, float k) { return -smin(-a, -b, k); }
float line(vec2 p, vec2 a, vec2 b) {
  vec2 q = p - a, d = b - a;
  return length(q - d * clamp(dot(q, d) / dot(d, d), 0.0, 1.0));
}

// Le fil de Relay, frappé dans l'anneau comme la marque d'un serrurier.
float emblem(vec2 p) {
  p /= 0.027;
  vec2 q = p.x < 0.0 ? -p : p;
  float thread = q.x > 6.0 && q.y > -7.0
    ? abs(length(q - vec2(6.0, -7.0)) - 7.0)
    : min(line(q, vec2(0.0), vec2(6.0, 0.0)), line(q, vec2(13.0, -7.0), vec2(13.0, -8.0)));
  float full = length(p - vec2(-13.0, 13.0)) - 5.4;
  float ring = abs(length(p - vec2(13.0, -13.0)) - 4.2) - 1.7;
  return min(min(thread - 1.7, full), ring) * 0.027;
}

// L'anneau : entre le rond et le carré.
float bow(vec2 p) {
  vec2 q = p - HEAD, h = q * q;
  return mix(length(q), sqrt(sqrt(dot(h, h))), 0.55) - 1.2;
}

// La silhouette d'une vraie clé : pointe, dents, épaulement, anneau percé.
float outline(vec2 p) {
  float blade = max(abs(p.y) - BLADE, p.x - 3.4);
  blade = smax(blade, dot(p - vec2(0.0, -0.1), vec2(-0.784, 0.621)), 0.05);
  blade = smax(blade, dot(p - vec2(0.0, -0.1), vec2(-0.855, -0.518)), 0.05);
  float bite = 9.0;
  for (int i = 0; i < 4; i++) {
    float x = abs(p.x - ${FIRST} - float(i) * ${STEP});
    bite = min(bite, BLADE - mix(-0.1, DEPTH[i], cut[i]) + 0.95 * max(x - 0.075, 0.0));
  }
  blade = smax(blade, (p.y - bite) * 0.72, 0.035);
  vec2 q = abs(p - vec2(3.2, 0.0)) - vec2(0.2, 0.55);
  float neck = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - 0.05;
  float d = smin(min(blade, neck), bow(p), 0.22);
  return smax(d, 0.27 - length(p - HOLE), 0.02);
}

// La même, sans ses dents : assez pour une ombre floue.
float blot(vec2 p) {
  vec2 q = abs(p - vec2(1.75, -0.06)) - vec2(1.65, 0.36);
  float blade = min(max(q.x, q.y), 0.0) + length(max(q, 0.0));
  return smax(smin(blade, bow(p), 0.5), 0.22 - length(p - HOLE), 0.2);
}

float metal(vec3 p) {
  float d = outline(p.xy);
  // Encore loin : la distance suffit, sans les détails.
  if (d > 0.3) return d - 0.02;
  // La lame est plate, l'anneau légèrement bombé.
  float thick = 0.125 + 0.05 * smoothstep(-0.1, 1.15, -bow(p.xy));
  if (p.x < 3.4) {
    // Les rainures fraisées, ouvertes à la pointe.
    thick -= 0.058 * smoothstep(0.03, -0.03, line(p.xy, vec2(-1.0, -0.17), vec2(3.08, -0.17)) - 0.085);
    thick -= 0.04 * smoothstep(0.024, -0.024, line(p.xy, vec2(-1.0, 0.1), vec2(2.92, 0.1)) - 0.036);
  } else {
    float panel = smax(smax(bow(p.xy) + 0.19, 3.52 - p.x, 0.5), 0.43 - length(p.xy - HOLE), 0.08);
    float mark = emblem(p.xy - vec2(4.07, 0.0));
    thick -= 0.04 * smoothstep(0.03, -0.03, panel) * smoothstep(-0.014, 0.02, mark);
  }
  vec2 w = vec2(d, abs(p.z) - thick) + 0.04;
  return min(max(w.x, w.y), 0.0) + length(max(w, 0.0)) - 0.04;
}

mat2 spin(float a) { float c = cos(a), s = sin(a); return mat2(c, -s, s, c); }
mat2 roll, yaw, tilt;
bool falling;
vec3 inKey(vec3 p) {
  p.x -= pose.z;
  p.xz = yaw * p.xz;
  p.yz = roll * p.yz;
  p.x += ${LONG / 2};
  return p;
}
float world(vec3 p) {
  float d = metal(inKey(p));
  if (falling) for (int i = 0; i < 4; i++) {
    if (drop[i] <= 0.0 || drop[i] >= 1.0) continue;
    d = smin(d, length(p - vec3(drops[i].xy, 0.0)) - drops[i].z, 0.02 + 0.16 * max(0.0, 1.0 - drop[i] * 2.0));
  }
  return d;
}

// Ce que le métal reflète : le couchant du bas de page, un horizon net, la page claire en dessous.
vec3 around(vec3 r) {
  float swell = silk(vec2(r.x * 1.1 + pose.w, r.y * 1.4 + 3.0));
  float y = r.y + swell * 0.2 + r.x * 0.32;
  vec3 up = mix(light(0.7), light(0.9), smoothstep(0.0, 0.26, y));
  up = mix(up, vec3(0.955, 0.965, 0.965), smoothstep(0.24, 0.52, y));
  up = mix(up, vec3(0.64, 0.75, 0.8), smoothstep(0.62, 1.0, y));
  vec3 down = mix(light(0.02), light(0.3), smoothstep(-0.02, -0.5, y));
  down = mix(down, vec3(0.6, 0.72, 0.77), smoothstep(-0.5, -1.0, y));
  return mix(down, up, smoothstep(-0.014, 0.014, y));
}

void main() {
  vec2 page = (vec2(gl_FragCoord.x, size.y - gl_FragCoord.y) - frame.xy) / frame.z;
  tilt = spin(frame.w);
  vec2 p = tilt * page;
  falling = any(notEqual(drop, floor(drop)));

  // L'ombre portée sur la page.
  float lift = cos(pose.x), edge = abs(sin(pose.x));
  float squash = (lift < 0.0 ? -1.0 : 1.0) * mix(1.0, abs(lift), 0.86);
  vec2 low = tilt * (page - vec2(0.06, 0.2));
  float under = blot(vec2(low.x - pose.z + ${LONG / 2}, low.y / squash));
  float dark = 0.36 * pow(1.0 - smoothstep(-0.2, 0.36, under), 1.7);
  ink = vec4(vec3(0.06, 0.15, 0.2) * dark, dark);

  float reach = (p.x < 0.2 ? 0.46 : 1.26) * abs(lift) + 0.2 * edge + 0.06;
  bool close = abs(p.y) < reach && abs(p.x - pose.z) < ${LONG / 2 + 0.15};
  if (falling) for (int i = 0; i < 4; i++) close = close || length(p - drops[i].xy) < 0.3;
  if (!close) return;

  roll = spin(pose.x);
  yaw = spin(pose.y);
  float px = 1.1 / frame.z;
  vec3 eye = vec3(0.0, 0.0, 13.0);
  vec3 ray = normalize(vec3(p, 0.0) - eye);
  float slab = 0.2 + 1.25 * edge + 2.8 * abs(sin(pose.y));
  float t = (slab - eye.z) / ray.z, end = (-slab - eye.z) / ray.z;
  float near = 1.0, best = t;
  for (int n = 0; n < 48 && t < end; n++) {
    float d = world(eye + ray * t);
    if (d < near) { near = d; best = t; }
    if (d < 0.0016) break;
    t += max(d * 0.8, 0.0016);
  }
  float cover = 1.0 - smoothstep(0.0016, px, near);
  if (cover <= 0.0) return;

  vec3 hit = eye + ray * best;
  vec2 e = vec2(1.0, -1.0) * 0.004;
  vec3 n = normalize(e.xyy * world(hit + e.xyy) + e.yyx * world(hit + e.yyx) + e.yxy * world(hit + e.yxy) + e.xxx * world(hit + e.xxx));
  vec3 r = reflect(ray, n);
  vec2 flat_ = r.xy * tilt;
  vec3 seen = vec3(flat_.x, -flat_.y, r.z);
  vec3 color = around(seen);
  vec3 lamp = normalize(vec3(-0.35, 0.62, 0.7));
  color += vec3(1.0, 0.97, 0.93) * 0.55 * smoothstep(0.93, 0.995, dot(seen, lamp));

  // Une entaille fraîche, ou celle qu'on montre du doigt, garde la chaleur du couchant.
  vec2 on = inKey(hit).xy;
  float glow = 0.0;
  for (int i = 0; i < 4; i++) {
    vec2 spot = on - vec2(${FIRST} + float(i) * ${STEP}, BLADE - DEPTH[i] * 0.8);
    glow += heat[i] * exp(-dot(spot, spot) * 16.0);
  }
  color = mix(color, vec3(1.0, 0.62, 0.3), min(glow, 1.0) * 0.82);

  ink = vec4(color * cover + ink.rgb * (1.0 - cover), cover + ink.a * (1.0 - cover));
}`;

/** Au repos : à peine penchée, l'horizon du couchant traverse la lame ; un peu de biais, on voit son épaisseur. */
const REST = 0.145;
const SIDE = 0.14;
/** L'anneau un peu plus haut que la pointe. */
const TILT = -0.12;

const clamp = (at: number) => Math.min(1, Math.max(0, at));
const out = (at: number) => 1 - (1 - clamp(at)) ** 3;
const inOut = (at: number) => {
  const t = clamp(at);
  return t < 0.5 ? 4 * t ** 3 : 1 - (2 - 2 * t) ** 3 / 2;
};

/** Entre deux coups de lime, et avant que le réglage ne s'éclaire. */
export const BEAT = 430;
export const LANDED = 800;

/** Une entaille, `ms` après le premier coup : sa profondeur, la goutte de métal qui tombe, la chaleur qui reste. */
export function notch(ms: number): [cut: number, drop: number, heat: number] {
  return [inOut(ms / 460), clamp((ms - 160) / 780), out(ms / 200) * (1 - inOut((ms - 500) / 1400))];
}

export type Spot = readonly [x: number, y: number];

/** La goutte part de l'entaille et retombe en cloche vers son réglage : où elle est, et sa taille. */
export function fall(at: number, from: Spot, to: Spot): [x: number, y: number, size: number] {
  const size = 0.15 * out(at / 0.2) * (1 - inOut((at - 0.6) / 0.4));
  return [from[0] + (to[0] - from[0]) * at, from[1] + (to[1] - from[1]) * at * at, size];
}

/** Le tour de clé, une fois tout taillé : un tour complet sur elle-même. */
export const turn = (ms: number) => Math.PI * 2 * inOut(ms / 1500);

/** Taille la clé de `root` : une entaille pour chacun des quatre premiers `li`, puis un tour de clé pour le dernier. */
export function carve(root: HTMLElement) {
  const canvas = root.querySelector("canvas")!;
  const rows = [...root.querySelectorAll("li")];
  const begun = [0, 0, 0, 0];
  const warm = [0, 0, 0, 0];
  const lean = { x: 0, y: 0, toX: 0, toY: 0 };
  let pointed = -1;
  let start = 0;
  let turned = 0;
  let last = 0;
  const zoom = () => Math.min(devicePixelRatio, innerWidth < 760 ? 2 : 1.6);

  const drawing = sky(
    canvas,
    KEY,
    (still) => {
      const time = performance.now();
      const ease = 1 - Math.exp(-Math.min(80, time - last) / 160);
      last = time;
      const page = canvas.getBoundingClientRect();
      const scale = canvas.width / Math.max(1, page.width);
      const unit = Math.min(page.height / 3.62, page.width / 6.1);

      if (!start && page.top < innerHeight * 0.55) start = time;
      begun.forEach((from, i) => {
        const before = i ? begun[i - 1] + BEAT : start + 800;
        if (!from && start && (!i || begun[i - 1]) && time > before) begun[i] = time;
      });
      const steps = begun.map((from) => (still ? [1, 1, 0] : notch(from ? time - from : 0)));
      begun.forEach((from, i) => {
        if (still || (from && time - from > LANDED)) rows[i].dataset.cut = "";
        warm[i] += ((i === pointed ? 1 : 0) - warm[i]) * ease;
      });
      if (!turned && begun[3] && time - begun[3] > 1100) turned = time;
      if (turned || still) rows[4].dataset.cut = "";

      lean.x += (lean.toX - lean.x) * ease;
      lean.y += (lean.toY - lean.y) * ease;
      const sway = still ? 0 : Math.sin(time / 1900) * 0.035;
      const slide = still ? 0 : 1.1 * (1 - out((time - (start || time)) / 1300));
      const drops = steps.flatMap(([, at], i) => {
        const left = rows[i].getBoundingClientRect().left - page.left + 44;
        const x = (left - page.width / 2) / unit;
        const y = (page.height * 0.55) / unit;
        const from: Spot = [FIRST + i * STEP - LONG / 2, BLADE - DEPTH[i] * 0.5];
        // La page, vue depuis la clé inclinée.
        const to: Spot = [
          x * Math.cos(TILT) + y * Math.sin(TILT),
          y * Math.cos(TILT) - x * Math.sin(TILT),
        ];
        return fall(at, from, to);
      });
      return {
        frame: [(page.width / 2) * scale, page.height * 0.45 * scale, unit * scale, TILT],
        cut: steps.map(([cut]) => cut),
        drop: steps.map(([, drop]) => drop),
        drops: new Float32Array(drops),
        heat: steps.map(([, , heat], i) => Math.max(heat, warm[i])),
        pose: [
          REST + sway + lean.y * 0.12 + (turned && !still ? turn(time - turned) : 0),
          SIDE + lean.x * 0.1,
          slide,
          still ? 0 : lean.x * 0.5,
        ],
      };
    },
    { scale: zoom, alpha: true, wait: 24 },
  );
  if (!drawing) return;
  root.dataset.carving = "";
  canvas.addEventListener("webglcontextlost", () => delete root.dataset.carving);

  // Toucher la clé lui fait refaire un tour.
  canvas.addEventListener("click", () => {
    if (turned && performance.now() - turned > 1500) turned = performance.now();
  });
  if (!matchMedia("(hover: hover) and (pointer: fine)").matches) return;
  root.addEventListener("pointermove", ({ clientX, clientY, target }) => {
    const page = canvas.getBoundingClientRect();
    lean.toX = ((clientX - page.left) / page.width) * 2 - 1;
    // Au-dessus du texte, elle reste dans sa plus belle lumière.
    const down = ((clientY - page.top) / page.height) * 2 - 1;
    lean.toY = target === canvas ? down : 0;
    pointed = rows.findIndex((row) => row.contains(target as Node));
  });
  root.addEventListener("pointerleave", () => {
    lean.toX = lean.toY = 0;
    pointed = -1;
  });
}
