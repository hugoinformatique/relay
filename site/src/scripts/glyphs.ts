/**
 * Des logos écrits en caractères de terminal, à même la page. Le shader lit leur place et leur tracé
 * dans le HTML : sans WebGL 2, les logos pleins restent affichés.
 */
import { COMMON, sky } from "./sky.ts";

/** Du plus léger au plus dense. Quatre signes de même poids par rang : ils se relaient sans que le ton change. */
const RAMP = ["    ", "·.'`", "-:~=", "+/<>", "corv", "aenx", "$8%#", "@&MW"];
const FONT = 'ui-monospace, "SF Mono", Menlo, Consolas, monospace';

const shader = (count: number) => `#version 300 es
${COMMON}
uniform sampler2D glyphs;
uniform sampler2D marks;
uniform float zoom;
uniform vec2 cell;
uniform vec3 halos[${count * 2}];
uniform vec3 beam;
uniform float reach;
uniform vec3 touch;
uniform float shown;
out vec4 ink;

void main() {
  vec2 p = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y);
  vec2 id = floor(p / cell);
  vec2 at = (id + 0.5) * cell / zoom;

  // Sous le pointeur, une loupe ; partout, un souffle de quelques pixels.
  vec2 away = at - touch.xy;
  float near = touch.z * exp(-dot(away, away) / 7800.0);
  vec2 from = at - away * near * 0.42;
  from += 2.6 * vec2(noise(at / 120.0 + time * 0.16), noise(at / 105.0 + vec2(4.0, 9.0) - time * 0.14));

  vec2 tap = cell / zoom * 0.25, whole = size / zoom;
  vec2 mark = (texture(marks, (from + tap) / whole).rg + texture(marks, (from - tap) / whole).rg
    + texture(marks, (from + vec2(tap.x, -tap.y)) / whole).rg + texture(marks, (from + vec2(-tap.x, tap.y)) / whole).rg) / 4.0;
  // Un bord franc : les yeux et le ventre du manchot restent ouverts.
  mark = smoothstep(0.22, 0.78, mark);

  // Autour de chaque logo, quelques signes épars, jamais sous le texte.
  float around = 0.0;
  for (int i = 0; i < ${count}; i++) {
    vec3 spot = halos[i * 2], wide = halos[i * 2 + 1];
    vec2 far = (at - spot.xy) / wide.xy;
    around = max(around, exp(-dot(far, far) * 1.7) * (1.0 - smoothstep(wide.z - 14.0, wide.z + 16.0, at.y)));
  }

  // Loin de tout logo, rien ne s'écrit : inutile de calculer la suite.
  ink = vec4(0.0);
  if (around < 0.2 && mark.r + mark.g < 0.01) return;

  float own = hash(id);
  float turn = hash(id + floor(time * (0.3 + own * 0.6) + own * 9.0));
  float swell = silk(at / 170.0);
  vec2 far = (at - beam.xy) / reach;
  float lit = clamp(beam.z * exp(-dot(far, far) * 1.5) * (1.0 + swell * 0.5) + near * 0.55, 0.0, 1.0);

  float sea = around * (0.16 + 0.15 * swell + 0.12 * (turn - 0.5) + lit * 0.05);
  float body = 0.8 + 0.15 * swell + 0.16 * (turn - 0.5) + lit * 0.14;
  float ghost = 0.45 + 0.1 * swell + 0.1 * (turn - 0.5) + near * 0.3;
  float level = mix(mix(sea, ghost, mark.g), body, mark.r);

  // Les signes arrivent un à un, de gauche à droite.
  level *= smoothstep(0.0, 0.12, shown * 1.5 - own * 0.3 - at.x / whole.x);

  float row = min(floor(clamp(level, 0.0, 0.999) * 8.0), 7.0);
  vec2 tile = vec2(floor(turn * 3.999), row);
  float cover = texelFetch(glyphs, ivec2(tile * cell + p - id * cell), 0).a;

  vec3 deep = mix(vec3(0.055, 0.125, 0.165), vec3(0.150, 0.360, 0.440), smoothstep(-0.5, 0.7, swell));
  vec3 color = mix(deep, vec3(0.770, 0.430, 0.180), smoothstep(0.12, 0.8, lit));
  float strength = mix(mix(0.42 + lit * 0.2, 0.6, mark.g), 1.0, mark.r);
  ink = vec4(color, 1.0) * cover * strength;
}`;

export type Spot = readonly [x: number, y: number];

const ease = (at: number) => {
  const t = Math.min(1, Math.max(0, at));
  return t * t * (3 - 2 * t);
};

const CYCLE = 8200;

/** Où se tient la lumière : elle s'allume sur `a`, passe à `b` et s'y attarde, puis s'éteint. */
export function beam(ms: number, a: Spot, b: Spot): [x: number, y: number, warm: number] {
  const at = (ms % CYCLE) / CYCLE;
  const along = ease((at - 0.2) / 0.24);
  const warm = ease(at / 0.1) * (1 - ease((at - 0.88) / 0.12));
  return [a[0] + (b[0] - a[0]) * along, a[1] + (b[1] - a[1]) * along, warm];
}

/** Les signes, rangés par densité, chacun dans une case de `width` par `height` pixels. */
function sheet(width: number, height: number): HTMLCanvasElement {
  const canvas = document.createElement("canvas");
  canvas.width = width * 4;
  canvas.height = height * RAMP.length;
  const pen = canvas.getContext("2d")!;
  pen.font = `600 ${height * 0.92}px ${FONT}`;
  pen.textAlign = "center";
  pen.textBaseline = "middle";
  RAMP.forEach((signs, row) =>
    [...signs].forEach((sign, column) => {
      pen.save();
      pen.beginPath();
      pen.rect(column * width, row * height, width, height);
      pen.clip();
      pen.fillText(sign, (column + 0.5) * width, (row + 0.54) * height);
      pen.restore();
    }),
  );
  return canvas;
}

/**
 * Écrit les `[data-mark]` de `root`. Les deux premiers se passent la lumière. `data-mark="fine"` épaissit
 * un tracé trop fin, `data-mark="later"` se devine à peine.
 */
export function write(root: HTMLElement) {
  const canvas = root.querySelector("canvas")!;
  const marks = [...root.querySelectorAll<HTMLElement>("[data-mark]")];
  const halos = new Float32Array(marks.length * 6);
  const spots: Spot[] = [];
  const touch = { x: 0, y: 0, now: 0, goal: 0 };
  let reach = 1;
  let cell = [8, 13];
  let start = 0;
  let last = 0;
  const zoom = () => Math.min(devicePixelRatio, 2);

  const drawing = sky(
    canvas,
    shader(marks.length),
    (still) => {
      const time = performance.now();
      // Les signes attendent d'être bien en vue pour arriver.
      if (!start && canvas.getBoundingClientRect().top < innerHeight * 0.55) start = time;
      const since = start ? time - start : 0;
      touch.now += (touch.goal - touch.now) * (1 - Math.exp(-Math.min(80, time - last) / 140));
      last = time;
      const [x, y, warm] = beam(Math.max(0, since - 900), spots[0], spots[1]);
      return {
        zoom: canvas.width / Math.max(1, canvas.clientWidth),
        cell,
        halos,
        // Sans mouvement, la lumière reste sur le serveur : c'est lui qui travaille.
        beam: new Float32Array(still ? [...spots[1], 1] : [x, y, warm]),
        reach,
        touch: new Float32Array([touch.x, touch.y, still ? 0 : touch.now]),
        shown: still ? 1 : Math.min(1, since / 1500),
      };
    },
    { scale: zoom, alpha: true, wait: 30 },
  );
  if (!drawing) return;

  const gl = canvas.getContext("webgl2")!;
  const program = gl.getParameter(gl.CURRENT_PROGRAM) as WebGLProgram;
  ["glyphs", "marks"].forEach((name, unit) => {
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    for (const side of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T])
      gl.texParameteri(gl.TEXTURE_2D, side, gl.CLAMP_TO_EDGE);
    const smooth = unit ? gl.LINEAR : gl.NEAREST;
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, smooth);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, smooth);
    gl.uniform1i(gl.getUniformLocation(program, name), unit);
  });
  const load = (unit: number, image: HTMLCanvasElement) => {
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image);
  };

  const measure = () => {
    const page = canvas.getBoundingClientRect();
    const plan = document.createElement("canvas");
    plan.width = Math.max(1, Math.round(page.width / 2));
    plan.height = Math.max(1, Math.round(page.height / 2));
    const pen = plan.getContext("2d")!;
    pen.globalCompositeOperation = "lighter";
    marks.forEach((mark, index) => {
      const svg = mark.querySelector("svg")!;
      const { left, top, width, height } = svg.getBoundingClientRect();
      const x = left - page.left;
      const y = top - page.top;
      const later = mark.dataset.mark === "later";
      const view = svg.viewBox.baseVal;
      pen.setTransform(width / view.width / 2, 0, 0, height / view.height / 2, x / 2, y / 2);
      pen.fillStyle = pen.strokeStyle = later ? "#0f0" : "#f00";
      pen.lineWidth = 0.26;
      for (const path of svg.querySelectorAll("path")) {
        const line = new Path2D(path.getAttribute("d")!);
        pen.fill(line, "evenodd");
        // Un trait plus fin qu'un signe se perdrait.
        if (mark.dataset.mark === "fine") pen.stroke(line);
      }
      spots[index] = [x + width / 2, y + height / 2];
      const spill = later ? 0.7 : 0.95;
      halos.set([...spots[index], 0, width * spill, height * (spill - 0.2), y + height], index * 6);
      if (index === 0) reach = width * 0.62;
    });
    const scale = zoom();
    const small = page.width < 760;
    cell = [Math.round((small ? 5.5 : 7) * scale), Math.round((small ? 8.5 : 11) * scale)];
    load(0, sheet(cell[0], cell[1]));
    load(1, plan);
    if (canvas.dataset.on !== undefined) drawing.draw();
  };
  new ResizeObserver(measure).observe(canvas);
  measure();

  if (matchMedia("(hover: hover) and (pointer: fine)").matches) {
    root.addEventListener("pointermove", ({ clientX, clientY }) => {
      const page = canvas.getBoundingClientRect();
      touch.x = clientX - page.left;
      touch.y = clientY - page.top;
      touch.goal = 1;
    });
    root.addEventListener("pointerleave", () => (touch.goal = 0));
  }
}
