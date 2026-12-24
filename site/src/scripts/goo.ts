/**
 * La réponse et le champ changés en une seule matière liquide : le shader lit leur place dans la page,
 * les relie par un col et y fait passer une goutte. Sans WebGL, leur fond CSS reste en place.
 */
import type { Box } from "./liquid.ts";
import { COMMON, sky } from "./sky.ts";

/** Le col entre deux blocs empilés : ses deux bouts, posés sur les bords qui se font face. `share` : sa place dans leur largeur commune. */
export function bridge(a: Box, b: Box, share: number): [number, number, number, number] {
  const from = Math.max(a.x, b.x);
  const x = from + (Math.min(a.x + a.width, b.x + b.width) - from) * share;
  return [x, a.y + a.height, x, b.y];
}

const SHADER = `#version 300 es
${COMMON}
uniform float zoom;
uniform vec3 boxes[4];
uniform vec3 lamps[2];
uniform vec3 link[2];
uniform vec3 bead;
uniform float warm;
out vec4 ink;

float fuse(float a, float b, float k) {
  float h = max(k - abs(a - b), 0.0) / k;
  return min(a, b) - h * h * h * k / 6.0;
}
float box(vec2 p, int i) {
  vec3 at = boxes[i * 2], half_ = boxes[i * 2 + 1];
  vec2 q = abs(p - at.xy) - half_.xy + at.z;
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - at.z;
}
float warmed(vec2 p) {
  vec2 way = link[1].xy - link[0].xy;
  float t = clamp(dot(p - link[0].xy, way) / max(dot(way, way), 1.0), 0.0, 1.0);
  vec2 far = p - bead.xy;
  float neck = length(p - mix(link[0].xy, link[1].xy, t)) - link[0].z - bead.z * 15.0 * exp(-dot(far, far) / 1100.0);
  return fuse(fuse(box(p, 0), box(p, 1), 10.0), neck, link[1].z);
}
float cover(float d) { return smoothstep(0.75, -0.75, d * zoom); }
void over(vec3 color, float alpha) { ink = vec4(color, 1.0) * alpha + ink * (1.0 - alpha); }
float lit(float d) { return dot(normalize(vec2(dFdx(d), dFdy(d)) + 1e-5), vec2(-0.45, 0.89)); }

void main() {
  vec2 p = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y) / zoom;
  // La surface respire : quelques pixels, lentement.
  vec2 q = p + 3.5 * vec2(noise(p / 170.0 + time * 0.13), noise(p / 150.0 + vec2(7.3, 2.1) - time * 0.11));
  ink = vec4(0.0);

  over(vec3(0.42, 0.33, 0.27), 0.13 * smoothstep(38.0, -34.0, warmed(q - vec2(0.0, 24.0))));

  float d = warmed(q);
  if (d < 2.0) {
    float wave = silk(p / 260.0);
    float sun = 0.0;
    for (int i = 0; i < 2; i++) {
      vec2 far = (p - lamps[i].xy) / lamps[i].z;
      sun += exp(-dot(far, far) * (1.15 - wave * 0.75));
    }
    vec2 way = p - mix(link[0].xy, link[1].xy, 0.5);
    sun += (0.34 + 0.4 * bead.z) * exp(-dot(way, way) / (link[0].z * link[0].z * 6.0));
    vec2 drop = p - bead.xy;
    sun += bead.z * 0.45 * exp(-dot(drop, drop) / 1500.0);
    // Le champ est tiède d'un bout à l'autre, et le bas de la réponse garde un horizon.
    float low = p.y - boxes[0].y - boxes[1].y;
    float horizon = exp(-low * low / 5200.0) * (0.3 + 0.22 * silk(vec2(p.x / 420.0, 3.0)));
    float g = sun * (0.8 + warm * 0.5) + warm * 0.1 + wave * 0.1 + horizon + 0.42 * smoothstep(12.0, -22.0, box(p, 1));
    g = clamp(g, 0.0, 1.0);
    vec3 color = mix(vec3(0.984, 0.990, 0.994), vec3(0.965, 0.900, 0.840), smoothstep(0.0, 0.6, g));
    color = mix(color, vec3(0.925, 0.765, 0.630), smoothstep(0.55, 1.0, g));
    float slope = lit(d), rim = smoothstep(-13.0, 0.0, d);
    color += rim * rim * max(slope, 0.0) * 0.05;
    color -= rim * rim * max(-slope, 0.0) * 0.09;
    over(color + (hash(p + fract(time)) - 0.5) / 110.0, cover(d));
  }
}`;

/** La goutte met ce temps à passer, en millisecondes. */
const PASS = 720;
/** Le col : sa place dans la largeur commune, sa demi-épaisseur et son évasement. */
const SHARE = 0.16;
const NECK = 26;
const FLARE = 62;

/** Anime les deux `[data-body]` de `root`, la réponse puis le champ. `[data-lamp]` : leurs deux lumières. */
export function pour(root: HTMLElement) {
  const canvas = root.querySelector("canvas")!;
  const bodies = [...root.querySelectorAll<HTMLElement>("[data-body]")];
  const lights = [...root.querySelectorAll<HTMLElement>("[data-lamp]")];
  const goal: Box[] = [];
  const now: Box[] = [];
  const round: number[] = [];
  const lamps = new Float32Array(6);
  const boxes = new Float32Array(12);
  let passing: number | undefined;
  let last = 0;

  const measure = () => {
    const origin = canvas.getBoundingClientRect();
    bodies.forEach((element, index) => {
      const { left, top, width, height } = element.getBoundingClientRect();
      goal[index] = {
        x: left - origin.left,
        y: top - origin.top,
        width,
        height,
      };
      now[index] ??= { ...goal[index] };
      round[index] = Math.min(
        parseFloat(getComputedStyle(element).borderTopLeftRadius) || 0,
        width / 2,
        height / 2,
      );
    });
    lights.forEach((element, index) => {
      const { left, top, width, height } = element.getBoundingClientRect();
      lamps.set([left - origin.left + width / 2, top - origin.top + height / 2, width], index * 3);
    });
  };
  measure();
  const watch = new ResizeObserver(() => {
    measure();
    // Un changement de largeur de la page se suit au pixel près ; seule une réponse plus longue coule.
    if (canvas.clientWidth !== width) goal.forEach((box, index) => (now[index] = { ...box }));
    width = canvas.clientWidth;
  });
  let width = canvas.clientWidth;
  for (const element of [canvas, ...bodies]) watch.observe(element);

  sky(
    canvas,
    SHADER,
    (still) => {
      const time = performance.now();
      const ease = still ? 1 : 1 - Math.exp(-Math.min(80, time - last) / 90);
      last = time;
      now.forEach((box, index) => {
        for (const side of ["x", "y", "width", "height"] as const)
          box[side] += (goal[index][side] - box[side]) * ease;
        boxes.set(
          [
            box.x + box.width / 2,
            box.y + box.height / 2,
            round[index],
            box.width / 2,
            box.height / 2,
            0,
          ],
          index * 6,
        );
      });

      const [ax, ay, bx, by] = bridge(now[0], now[1], SHARE);
      const step = passing === undefined ? 0 : Math.min(1, (time - passing) / PASS);
      if (step === 1) passing = undefined;
      // La goutte part du champ, gonfle le col et se fond dans la réponse.
      const at = 1.4 - step * step * (3 - 2 * step) * 1.8;
      return {
        zoom: canvas.width / Math.max(1, canvas.clientWidth),
        boxes,
        lamps,
        link: new Float32Array([ax, ay, NECK, bx, by, FLARE]),
        bead: new Float32Array([
          ax + (bx - ax) * at,
          ay + (by - ay) * at,
          still ? 0 : Math.sin(Math.PI * step),
        ]),
        warm: still ? 0 : Math.sin(Math.PI * step),
      };
    },
    {
      scale: () =>
        Math.min(
          devicePixelRatio,
          2,
          Math.sqrt(1.6e6 / Math.max(1, canvas.clientWidth * canvas.clientHeight)),
        ),
      alpha: true,
      wait: 15,
    },
  );

  return {
    /** Fait passer une goutte par le col, du champ à la réponse. */
    pass() {
      passing = performance.now();
    },
  };
}
