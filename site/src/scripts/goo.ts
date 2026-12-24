/**
 * Des blocs de la page changés en matière liquide : le shader lit leur place dans la page,
 * les relie par un col et y fait passer une goutte. Sans WebGL, leur fond CSS reste en place.
 */
import type { Box } from "./liquid.ts";
import { COMMON, sky } from "./sky.ts";

/** Le col entre deux blocs voisins : ses deux bouts, posés sur les bords qui se font face. `share` : sa place le long de ces bords. */
export function bridge(a: Box, b: Box, share = 0.5): [number, number, number, number] {
  const along = (from: number, to: number) => from + (to - from) * share;
  if (b.x >= a.x + a.width) {
    const y = along(Math.max(a.y, b.y), Math.min(a.y + a.height, b.y + b.height));
    return [a.x + a.width, y, b.x, y];
  }
  const x = along(Math.max(a.x, b.x), Math.min(a.x + a.width, b.x + b.width));
  return [x, a.y + a.height, x, b.y];
}

/** `count` blocs. Les deux premiers sont allumés et reliés, les suivants attendent, éteints. */
const shader = (count: number) => `#version 300 es
${COMMON}
uniform float zoom;
uniform float clear;
uniform vec3 boxes[${count * 2}];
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

  over(mix(vec3(0.06, 0.14, 0.19), vec3(0.42, 0.33, 0.27), clear), mix(0.2, 0.13, clear) * smoothstep(38.0, -34.0, warmed(q - vec2(0.0, 24.0))));

${
  count > 2
    ? `  float cold = 1e3;
  for (int i = 2; i < ${count}; i++) cold = min(cold, box(q, i));
  float edge = smoothstep(-16.0, 0.0, cold);
  vec3 mist = vec3(0.808, 0.863, 0.894) + noise(p / 90.0 + time * 0.1) * 0.012;
  over(mist + edge * lit(cold) * 0.1, cover(cold));`
    : ""
}

  float d = warmed(q);
  if (d < 2.0) {
    float wave = silk(p / 260.0);
    float sun = 0.0;
    for (int i = 0; i < 2; i++) {
      vec2 far = (p - lamps[i].xy) / lamps[i].z;
      // Au couchant, le texte est à droite de la lumière : elle s'y éteint plus vite.
      float side = 1.0 - 0.85 * (1.0 - clear) * smoothstep(0.25, 1.5, far.x + wave * 0.25);
      sun += side * exp(-dot(far, far) * (1.15 - wave * mix(0.4, 0.75, clear)));
    }
    vec2 way = p - mix(link[0].xy, link[1].xy, 0.5);
    sun += (0.34 + 0.4 * bead.z) * exp(-dot(way, way) / (link[0].z * link[0].z * 6.0));
    vec2 drop = p - bead.xy;
    sun += bead.z * 0.45 * exp(-dot(drop, drop) / 1500.0);
    vec3 dusk = light(clamp(0.18 + wave * 0.06 + sun * 0.8, 0.0, 1.0));
    // Le champ est tiède d'un bout à l'autre, et le bas de la réponse garde un horizon.
    float low = p.y - boxes[0].y - boxes[1].y;
    float horizon = exp(-low * low / 5200.0) * (0.3 + 0.22 * silk(vec2(p.x / 420.0, 3.0)));
    float g = sun * (0.8 + warm * 0.5) + warm * 0.1 + wave * 0.1 + horizon + 0.42 * smoothstep(12.0, -22.0, box(p, 1));
    g = clamp(g, 0.0, 1.0);
    vec3 day = mix(vec3(0.984, 0.990, 0.994), vec3(0.965, 0.900, 0.840), smoothstep(0.0, 0.6, g));
    day = mix(day, vec3(0.925, 0.765, 0.630), smoothstep(0.55, 1.0, g));
    vec3 color = mix(dusk, day, clear);
    float slope = lit(d), rim = smoothstep(-13.0, 0.0, d);
    color += rim * rim * max(slope, 0.0) * mix(0.2, 0.05, clear);
    color -= rim * rim * max(-slope, 0.0) * mix(0.03, 0.09, clear);
    over(color + (hash(p + fract(time)) - 0.5) / 110.0, cover(d));
  }
}`;

const PASS = 720;

/**
 * Anime les `[data-body]` de `root`. `[data-lamp]` : là où se tient la lumière de chacun des deux premiers.
 * `share` : la place du col ; `neck` : sa demi-épaisseur ; `clear` : matière claire au lieu du couchant.
 */
export function pour(
  root: HTMLElement,
  { clear = false, share = 0.5, neck = 20, flare = 60, glow = 1 } = {},
) {
  const canvas = root.querySelector("canvas")!;
  const bodies = [...root.querySelectorAll<HTMLElement>("[data-body]")];
  const lights = [...root.querySelectorAll<HTMLElement>("[data-lamp]")];
  const goal: Box[] = [];
  const now: Box[] = [];
  const round: number[] = [];
  const lamps = new Float32Array(6);
  const boxes = new Float32Array(bodies.length * 6);
  const drift = bodies.map(() => ({ x: 0, y: 0 }));
  let passing: { start: number; back: boolean } | undefined;
  let last = 0;

  const measure = () => {
    const origin = canvas.getBoundingClientRect();
    bodies.forEach((element, index) => {
      const { left, top, width, height } = element.getBoundingClientRect();
      goal[index] = {
        x: left - origin.left - drift[index].x,
        y: top - origin.top - drift[index].y,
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
      lamps.set(
        [left - origin.left + width / 2, top - origin.top + height / 2, width * glow],
        index * 3,
      );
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

  const drawing = sky(
    canvas,
    shader(bodies.length),
    (still) => {
      const time = performance.now();
      const ease = still ? 1 : 1 - Math.exp(-Math.min(80, time - last) / 90);
      last = time;
      bodies.forEach((element, index) => {
        const box = now[index];
        for (const side of ["x", "y", "width", "height"] as const)
          box[side] += (goal[index][side] - box[side]) * ease;
        if (index > 1) {
          const beat = time / 1000 + index * 2.1;
          drift[index] = still
            ? { x: 0, y: 0 }
            : { x: Math.sin(beat * 0.53) * 5, y: Math.sin(beat * 0.81) * 7 };
          element.style.transform = still
            ? ""
            : `translate3d(${drift[index].x}px, ${drift[index].y}px, 0)`;
        }
        const { x, y } = drift[index];
        boxes.set(
          [
            box.x + box.width / 2 + x,
            box.y + box.height / 2 + y,
            round[index],
            box.width / 2,
            box.height / 2,
            0,
          ],
          index * 6,
        );
      });

      const [ax, ay, bx, by] = bridge(now[0], now[1], share);
      const step = passing ? Math.min(1, (time - passing.start) / PASS) : 0;
      if (step === 1) passing = undefined;
      // La goutte part d'un bloc, gonfle le col et se fond dans l'autre.
      const along = step * step * (3 - 2 * step) * 1.8 - 0.4;
      const at = passing?.back ? 1 - along : along;
      return {
        zoom: canvas.width / Math.max(1, canvas.clientWidth),
        clear: clear ? 1 : 0,
        boxes,
        lamps,
        link: new Float32Array([ax, ay, neck, bx, by, flare]),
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
    drawn: Boolean(drawing),
    /** Fait passer une goutte par le col, du premier bloc au second, ou l'inverse. */
    pass(back = false) {
      passing = { start: performance.now(), back };
    },
  };
}
