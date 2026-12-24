/**
 * La lumière de Relay : un couchant liquide dessiné par un shader, sans bibliothèque.
 * Le dégradé est celui du bas de page ; sans WebGL, un dégradé CSS reste affiché à sa place.
 */
const COMMON = `
precision highp float;
uniform vec2 size;
uniform float time;

float hash(vec2 p) {
  p = fract(p * vec2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y) * 2.0 - 1.0;
}
float silk(vec2 p) {
  vec2 q = vec2(noise(p + time * 0.05), noise(p + vec2(5.2, 1.3) - time * 0.04));
  return noise(p + q * 1.3 + vec2(time * 0.03, 0.0)) * 0.7 + noise(p * 2.1 + q * 2.0) * 0.3;
}
vec3 light(float level) {
  vec3 c = vec3(0.059, 0.114, 0.145);
  c = mix(c, vec3(0.114, 0.267, 0.329), smoothstep(0.0, 0.3, level));
  c = mix(c, vec3(0.310, 0.490, 0.553), smoothstep(0.26, 0.56, level));
  c = mix(c, vec3(0.788, 0.608, 0.471), smoothstep(0.52, 0.78, level));
  c = mix(c, vec3(0.941, 0.827, 0.729), smoothstep(0.76, 0.93, level));
  return mix(c, vec3(0.965, 0.914, 0.863), smoothstep(0.92, 1.0, level));
}
vec4 shade(float level, vec2 at) {
  return vec4(light(level) + (hash(at + fract(time)) - 0.5) / 90.0, 1.0);
}
`;

/** Le soir : l'horizon `line` (en pixels) descend et s'éteint quand `fall` va de 0 à 1. */
export const DUSK = `${COMMON}
uniform float line;
uniform float reach;
uniform float fall;
void main() {
  vec2 at = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y);
  float wave = silk(vec2(at.x / reach * 0.4, at.y / reach * 0.62));
  float lean = (at.x / size.x - 0.5) * 0.42;
  float d = (line + fall * reach * 0.55 - at.y) / reach - lean + wave * 0.34;
  float up = exp(-d * d * mix(2.8, 3.2, fall));
  float down = exp(-d * d * 1.5);
  float level = d > 0.0 ? mix(mix(0.27, 0.08, fall), mix(1.0, 0.68, fall), up) : mix(0.12, mix(1.0, 0.68, fall), down);
  level = mix(level, 0.0, smoothstep(size.y - reach * 0.7, size.y - reach * 0.05, at.y));
  gl_FragColor = shade(level, at);
}`;

/**
 * Les vases communicants : huit cases sur une ligne, chacune remplie de lumière par le fond.
 * `along` : centre, demi-largeur et remplissage ; `across` : haut et fond. `turned` : la ligne est empilée, le fond est à droite.
 */
export const VESSELS = `${COMMON}
uniform vec3 along[8];
uniform vec3 across[8];
uniform float turned;
uniform float unit;
void main() {
  vec2 at = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y);
  vec2 p = mix(at, at.yx, turned);
  float wave = silk(at / (520.0 * unit));
  float level = 0.0;
  float sum = 0.0001;
  for (int i = 0; i < 8; i++) {
    vec3 a = along[i];
    vec3 b = across[i];
    float far = max(abs(p.x - a.x) - a.y, 0.0) / (9.0 * unit);
    float near = exp(-far * far);
    float tall = b.y - b.x;
    float s = (b.y - p.y) / tall;
    // La surface est un petit couchant : large, floue, et elle ondule.
    float soft = 70.0 * unit / tall;
    float full = 1.0 - smoothstep(-soft, soft, s - a.z * (1.0 + 4.0 * soft) + 2.0 * soft + wave * soft * 0.9);
    vec2 q = vec2((p.x - a.x) / a.y, s * 2.0 - 1.0);
    float m = pow(dot(q * q, abs(q)), 0.3333);
    float body = 1.0 - smoothstep(0.4, 1.2, m + wave * 0.3) * 0.19;
    level += near * mix(0.155 + 0.13 * (1.0 - s) * (1.0 - s) + wave * 0.04, body, full);
    sum += near;
  }
  gl_FragColor = shade(level / sum, at);
}`;

type Values = Record<string, number | readonly number[] | Float32Array>;

/** Dessine tant que le canevas est à l'écran, à 30 images par seconde au plus sauf avis contraire. `values` parle en pixels du canevas. */
export function sky(
  canvas: HTMLCanvasElement,
  fragment: string,
  values: (still: boolean) => Values,
  // Tout est flou dans un ciel : une demi-définition suffit, et le navigateur lisse le reste.
  { scale = (): number => 0.5, alpha = false, wait = 32 } = {},
) {
  const modern = fragment.startsWith("#version 300 es");
  const gl = canvas.getContext(modern ? "webgl2" : "webgl", {
    antialias: false,
    alpha,
    powerPreference: "low-power",
  }) as WebGLRenderingContext | null;
  if (!gl) return;

  const program = gl.createProgram();
  for (const [kind, source] of [
    [
      gl.VERTEX_SHADER,
      `${modern ? "#version 300 es\nin" : "attribute"} vec2 p; void main() { gl_Position = vec4(p, 0, 1); }`,
    ],
    [gl.FRAGMENT_SHADER, fragment],
  ] as const) {
    const shader = gl.createShader(kind);
    if (!shader) return;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return;
  gl.useProgram(program);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.bindAttribLocation(program, 0, "p");
  gl.vertexAttribPointer(gl.getAttribLocation(program, "p"), 2, gl.FLOAT, false, 0, 0);

  const place = new Map<string, WebGLUniformLocation | null>();
  const still = matchMedia("(prefers-reduced-motion: reduce)");
  let seen = false;
  let frame = 0;
  let last = 0;

  const send = (name: string, value: Values[string]) => {
    if (!place.has(name)) place.set(name, gl.getUniformLocation(program, name));
    const at = place.get(name) ?? null;
    const list = typeof value === "number" ? [value] : value;
    if (list.length === 1) gl.uniform1f(at, list[0]);
    else if (list.length === 2) gl.uniform2f(at, list[0], list[1]);
    else if (list.length === 4) gl.uniform4f(at, list[0], list[1], list[2], list[3]);
    else gl.uniform3fv(at, list as Float32Array);
  };

  const draw = () => {
    send("time", still.matches ? 12 : 12 + performance.now() / 1000);
    for (const [name, value] of Object.entries(values(still.matches))) {
      send(name, value);
    }
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    canvas.dataset.on = "";
  };

  const loop = (now: number) => {
    frame = requestAnimationFrame(loop);
    if (now - last < wait) return;
    last = now;
    draw();
  };

  const run = () => {
    cancelAnimationFrame(frame);
    if (!seen) return;
    if (still.matches) draw();
    else frame = requestAnimationFrame(loop);
  };

  new ResizeObserver(() => {
    canvas.width = Math.max(1, Math.round(canvas.clientWidth * scale()));
    canvas.height = Math.max(1, Math.round(canvas.clientHeight * scale()));
    gl.viewport(0, 0, canvas.width, canvas.height);
    send("size", [canvas.width, canvas.height]);
    if (seen) draw();
  }).observe(canvas);
  new IntersectionObserver(([entry]) => {
    seen = entry.isIntersecting;
    run();
  }).observe(canvas);
  still.addEventListener("change", run);
  canvas.addEventListener("webglcontextlost", () => {
    seen = false;
    run();
    delete canvas.dataset.on;
  });

  return { draw };
}
