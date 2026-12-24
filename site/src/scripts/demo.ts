import { clock, DURATION, elapsedAt, LENGTH, minuteAt, nightAt } from "./night.ts";

const OPEN = 16; // incliné comme la vue : l'écran fait face au visiteur, donc net
const CLOSED = -90;

function setup(demo: HTMLElement) {
  const find = <T extends HTMLElement>(name: string) => demo.querySelector<T>(`[data-${name}]`)!;
  const lid = find("lid");
  const light = find("light");
  const night = find("night");
  const dawn = find("dawn");
  const lamp = find("lamp");
  const time = find("clock");
  const range = find<HTMLInputElement>("range");
  const past = find("past");
  const play = find<HTMLButtonElement>("play");
  const steps = [...demo.querySelectorAll<HTMLElement>("[data-step]")];
  const links = document.querySelectorAll<HTMLAnchorElement>("[data-replay]");
  const still = matchMedia("(prefers-reduced-motion: reduce)");

  let minute = 0;
  let frame = 0;

  function draw(next: number) {
    minute = next;
    const state = nightAt(minute);
    const lowered = still.matches ? Math.round(state.lid) : state.lid;
    lid.style.transform = `rotateX(${OPEN + (CLOSED - OPEN) * lowered}deg)`;
    light.style.opacity = String(1 - lowered);
    night.style.opacity = String(state.night);
    dawn.style.opacity = String(state.dawn);
    lamp.style.opacity = String(state.night * (1 - state.dawn));
    past.style.clipPath = `inset(0 ${100 - (minute / LENGTH) * 100}% 0 0)`;
    demo.toggleAttribute("data-connected", state.connected);
    demo.toggleAttribute("data-morning", state.morning);
    steps.forEach((step, index) => step.toggleAttribute("data-done", index < state.steps));
    const now = clock(minute);
    if (time.textContent !== now) time.textContent = now;
    range.value = String(Math.round(minute));
    range.setAttribute(
      "aria-valuetext",
      `${now}, ${state.connected ? "Mac ouvert" : "Mac fermé"}, le serveur travaille`,
    );
  }

  function label() {
    const state = frame ? "pause" : minute >= LENGTH ? "replay" : "play";
    play.dataset.state = state;
    play.setAttribute(
      "aria-label",
      { pause: "Mettre en pause", replay: "Rejouer la nuit", play: "Faire passer la nuit" }[state],
    );
    if (state === "replay") for (const link of links) link.textContent = "Rejouer la nuit";
  }

  function stop() {
    cancelAnimationFrame(frame);
    frame = 0;
    label();
  }

  function start(from: number) {
    cancelAnimationFrame(frame);
    if (still.matches) {
      draw(LENGTH);
      return stop();
    }
    const origin = performance.now() - elapsedAt(from);
    const tick = (now: number) => {
      draw(minuteAt(now - origin));
      if (now - origin >= DURATION) return stop();
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    label();
  }

  range.addEventListener("input", () => {
    seen.disconnect();
    stop();
    draw(range.valueAsNumber);
    label();
  });
  play.addEventListener("click", () => {
    seen.disconnect();
    if (frame) stop();
    else start(minute >= LENGTH ? 0 : minute);
  });
  for (const link of links) {
    link.addEventListener("click", () => {
      seen.disconnect();
      start(0);
    });
  }

  // Première visite : la nuit passe toute seule, une fois.
  const seen = new IntersectionObserver(
    ([entry]) => {
      if (!entry.isIntersecting || still.matches) return;
      seen.disconnect();
      start(0);
    },
    { threshold: 0.5 },
  );
  seen.observe(find("laptop"));

  demo.dataset.ready = "";
  draw(0);
  label();
}

document.querySelectorAll<HTMLElement>("[data-demo]").forEach(setup);
