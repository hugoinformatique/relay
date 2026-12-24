/**
 * La clé du serveur : une clé de métal, taillée d'une entaille par protection. Elle est dessinée par un shader
 * (une forme pleine, sans modèle ni bibliothèque) ; sans WebGL 2, une image d'elle reste affichée.
 */
import { COMMON, sky } from "./sky.ts";

const KEY = `#version 300 es
${COMMON}
uniform vec4 frame;   // origine de la clé (x, y), son unité et l'écart entre deux entailles
uniform float tall;   // 1 quand la clé est dressée
uniform vec4 cut;     // chaque entaille, de 0 (métal plein) à 1 (taillée)
uniform vec4 drop;    // le métal qui s'en détache, de 0 à 1
uniform vec4 heat;    // la chaleur qui reste dans l'entaille
uniform vec4 pose;    // roulis, lacet, glissement, reflet
out vec4 ink;

const float BLADE = 0.25;
const float AT = 0.48;
const vec4 DEPTH = vec4(0.21, 0.28, 0.16, 0.25);

float smin(float a, float b, float k) {
  float h = max(k - abs(a - b), 0.0) / k;
  return min(a, b) - h * h * h * k / 6.0;
}
float smax(float a, float b, float k) { return -smin(-a, -b, k); }
float line(vec2 p, vec2 a, vec2 b) {
  vec2 q = p - a, d = b - a;
  return length(q - d * clamp(dot(q, d) / dot(d, d), 0.0, 1.0));
}

float pitch;
float bow;
int slot(float x) { return int(clamp(floor(x / pitch - AT + 0.5), 0.0, 3.0)); }

// Le fil de Relay, gravé dans l'anneau : l'un de ses deux points est le trou du porte-clés.
vec2 emblem(vec2 p) {
  p = (tall > 0.5 ? p.yx : p) / 0.0166;
  vec2 q = p.x < 0.0 ? -p : p;
  float thread = q.x > 6.0 && q.y > -7.0
    ? abs(length(q - vec2(6.0, -7.0)) - 7.0)
    : min(line(q, vec2(0.0), vec2(6.0, 0.0)), line(q, vec2(13.0, -7.0), vec2(13.0, -11.0)));
  float dot_ = length(p - vec2(-13.0, 12.0)) - 5.6;
  return vec2(min(thread - 1.7, dot_), length(p - vec2(13.0, -12.0)) - 6.4) * 0.0166;
}

// La silhouette.
float outline(vec2 p) {
  float blade = smax(abs(p.y) - BLADE, p.x - bow - 0.3, 0.1);
  blade = smax(blade, dot(p - vec2(0.03, -0.02), vec2(-0.6, 0.8)), 0.12);
  blade = smax(blade, dot(p - vec2(0.03, -0.02), vec2(-0.6, -0.8)), 0.12);
  int i = slot(p.x);
  float x = p.x - (float(i) + AT) * pitch;
  float deep = mix(-0.12, DEPTH[i], cut[i]);
  blade = smax(blade, (p.y - BLADE + deep - 0.85 * (sqrt(x * x + 0.006) - 0.077)) * 0.76, 0.12);
  // Un carré tout en courbes, comme l'icône de l'app.
  vec2 h = p - vec2(bow, 0.0);
  h *= h;
  float head = sqrt(sqrt(dot(h, h))) - 0.455;
  float d = smin(blade, head, 0.34);
  return smax(d, -emblem(p - vec2(bow, 0.0)).y, 0.03);
}

float solid(vec3 p) {
  float d = outline(p.xy);
  // Encore loin : la distance suffit, sans la gravure.
  if (d > 0.2 && drop[slot(p.x)] <= 0.0) return d - 0.02;
  float thick = 0.07 + 0.05 * smoothstep(-0.06, 0.34, -d);
  float channel = line(p.xy, vec2(0.5, -0.125), vec2(bow - 0.62, -0.125)) - 0.027;
  thick -= 0.034 * smoothstep(0.022, -0.022, channel);
  if (p.x > bow - 0.5) thick -= 0.03 * smoothstep(0.012, -0.014, emblem(p.xy - vec2(bow, 0.0)).x);
  vec2 w = vec2(d, abs(p.z) - thick) + 0.055;
  float key = min(max(w.x, w.y), 0.0) + length(max(w, 0.0)) - 0.055;

  int i = slot(p.x);
  float s = drop[i];
  if (s > 0.0 && s < 1.0) {
    vec3 at = vec3((float(i) + AT) * pitch, mix(BLADE - 0.12, 0.6, s * s), 0.0);
    float size = 0.088 * smoothstep(0.0, 0.18, s) * (1.0 - smoothstep(0.5, 1.0, s));
    key = smin(key, length(p - at) - size, 0.1 * (1.0 - s));
  }
  return key;
}

mat2 spin(float a) { float c = cos(a), s = sin(a); return mat2(c, -s, s, c); }
mat2 roll, yaw;
float middle;
float world(vec3 p) {
  p.x -= middle + pose.z;
  p.xz = yaw * p.xz;
  p.yz = roll * p.yz;
  p.x += middle;
  return solid(p);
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
  vec2 at = (vec2(gl_FragCoord.x, size.y - gl_FragCoord.y) - frame.xy) / frame.z;
  vec2 p = tall > 0.5 ? at.yx : at;
  pitch = frame.w;
  bow = pitch * 5.0 - 0.46;
  middle = pitch * 2.5;
  ink = vec4(0.0);

  // L'ombre portée sur la page.
  float lift = cos(pose.x), edge = abs(sin(pose.x));
  float squash = (lift < 0.0 ? -1.0 : 1.0) * mix(1.0, abs(lift), 0.8);
  vec2 low = p - (tall > 0.5 ? vec2(0.11, 0.05) : vec2(0.03, 0.12));
  float under = outline(vec2(low.x - pose.z, low.y / squash));
  float dark = 0.34 * pow(1.0 - smoothstep(-0.12, 0.18, under), 1.6);
  ink = vec4(vec3(0.06, 0.15, 0.2) * dark, dark);

  int i = slot(p.x);
  bool falling = drop[i] > 0.0 && drop[i] < 1.0;
  if (!falling && abs(p.y) > (p.x < bow - 0.9 ? 0.3 : 0.5) * abs(lift) + 0.16 * edge + 0.03) return;

  roll = spin(pose.x);
  yaw = spin(pose.y);
  float px = 1.1 / frame.z;
  vec3 eye = vec3(middle, 0.0, 8.0);
  vec3 ray = normalize(vec3(p, 0.0) - eye);
  float slab = 0.15 + 0.47 * edge + 3.0 * abs(sin(pose.y));
  float t = (slab - eye.z) / ray.z, end = (-slab - eye.z) / ray.z;
  float near = 1.0, best = t;
  for (int n = 0; n < 44 && t < end; n++) {
    float d = world(eye + ray * t);
    if (d < near) { near = d; best = t; }
    if (d < 0.0012) break;
    t += max(d * 0.86, 0.0012);
  }
  float cover = 1.0 - smoothstep(0.0012, px, near);
  if (cover <= 0.0) return;

  vec3 hit = eye + ray * best;
  vec2 e = vec2(1.0, -1.0) * 0.0022;
  vec3 n = normalize(e.xyy * world(hit + e.xyy) + e.yyx * world(hit + e.yyx) + e.yxy * world(hit + e.yxy) + e.xxx * world(hit + e.xxx));
  vec3 r = reflect(ray, n);
  // Dressée, elle prend la lumière de biais, sinon sa face resterait dans l'ombre.
  vec3 seen = tall > 0.5 ? vec3(-0.5 * r.x - 0.86 * r.y, 0.5 * r.y - 0.86 * r.x, r.z) : vec3(r.x, -r.y, r.z);
  vec3 color = around(seen);
  vec3 lamp = normalize(vec3(-0.35, 0.62, 0.7));
  color += vec3(1.0, 0.97, 0.93) * 0.55 * smoothstep(0.93, 0.995, dot(seen, lamp));

  // Une entaille fraîche, ou celle qu'on montre du doigt, garde la chaleur du couchant.
  vec2 spot = hit.xy - vec2((float(i) + AT) * pitch + pose.z, BLADE - DEPTH[i] * 0.6);
  color = mix(color, vec3(1.0, 0.62, 0.3), clamp(heat[i] * exp(-dot(spot, spot) * 34.0), 0.0, 1.0) * 0.82);

  ink = vec4(color * cover + ink.rgb * (1.0 - cover), cover + ink.a * (1.0 - cover));
}`;

/** À peine penchée : l'horizon du couchant traverse la lame. */
const REST = 0.1;

const clamp = (at: number) => Math.min(1, Math.max(0, at));
const out = (at: number) => 1 - (1 - clamp(at)) ** 3;
const inOut = (at: number) => {
  const t = clamp(at);
  return t < 0.5 ? 4 * t ** 3 : 1 - (2 - 2 * t) ** 3 / 2;
};

/** Entre deux coups de lime, et avant que le réglage ne s'éclaire. */
export const BEAT = 430;
export const LANDED = 620;

/** Une entaille, `ms` après le premier coup : sa profondeur, la goutte de métal qui tombe, la chaleur qui reste. */
export function notch(ms: number): [cut: number, drop: number, heat: number] {
  return [inOut(ms / 460), clamp((ms - 160) / 620), out(ms / 200) * (1 - inOut((ms - 500) / 1400))];
}

/** Le tour de clé, une fois tout taillé : un tour complet sur elle-même. */
export const turn = (ms: number) => Math.PI * 2 * inOut(ms / 1500);

/** Taille la clé de `root` : une entaille par `li`, à mesure qu'ils sont en vue. Le dernier longe l'anneau. */
export function carve(root: HTMLElement) {
  const canvas = root.querySelector("canvas")!;
  const list = root.querySelector("ul")!;
  const rows = [...list.children] as HTMLElement[];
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
      const box = list.getBoundingClientRect();
      const tall = page.height > page.width;
      const scale = canvas.width / Math.max(1, page.width);
      const unit = (tall ? page.width : page.height) / 1.32;

      if (!start && page.top < innerHeight * 0.62) start = time;
      begun.forEach((from, i) => {
        if (
          from ||
          !start ||
          time < (i ? begun[i - 1] + BEAT : start + 800) ||
          (i && !begun[i - 1])
        )
          return;
        if (rows[i].getBoundingClientRect().top < innerHeight * 0.8) begun[i] = time;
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
      const sway = still ? 0 : Math.sin(time / 1900) * 0.07;
      const slide = still ? 0 : 0.7 * (1 - out((time - (start || time)) / 1300));
      return {
        frame: [
          (tall ? page.width * 0.42 : box.left - page.left) * scale,
          (tall ? box.top - page.top : page.height * 0.42) * scale,
          unit * scale,
          (tall ? box.height : box.width) / 5 / unit,
        ],
        tall: tall ? 1 : 0,
        cut: steps.map(([cut]) => cut),
        drop: steps.map(([, drop]) => drop),
        heat: steps.map(([, , heat], i) => Math.max(heat, warm[i])),
        pose: [
          REST + sway + lean.y * 0.13 + (turned && !still ? turn(time - turned) : 0),
          lean.x * 0.07,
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
