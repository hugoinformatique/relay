import { useEffect, useLayoutEffect, useRef, type ReactNode } from "react";
import { cameByKey } from "@/lib/press";
import css from "./liquid.module.css";
import {
  animate,
  Flow,
  fly,
  isStill,
  living,
  pair,
  plain,
  pull,
  stream,
  type Bead,
  type Box,
  type Spring,
} from "./liquid";

const boxOf = ({ x, y, width, height }: DOMRect): Box => ({ x, y, width, height });

/**
 * La goutte posée sous l'élément choisi d'un groupe : elle coule vers le suivant. Au clavier elle y
 * est tout de suite. Le parent la contient et doit être positionné.
 */
export function Drop({ selector, radius = 99 }: { selector: string; radius?: number }) {
  const svg = useRef<SVGSVGElement>(null);
  const flow = useRef<Flow>(undefined);
  const known = useRef("");
  useLayoutEffect(() => {
    const host = svg.current?.parentElement;
    const path = svg.current?.querySelector("path");
    if (!host || !path) return;
    flow.current ??= new Flow((shape) => path.setAttribute("d", shape));
    const place = (jump: boolean) => {
      const target = host.querySelector<HTMLElement>(selector);
      if (!target) {
        known.current = "";
        path.removeAttribute("d");
        return;
      }
      const box = {
        x: target.offsetLeft,
        y: target.offsetTop,
        width: target.offsetWidth,
        height: target.offsetHeight,
      };
      const next = Object.values(box).join(" ");
      if (next === known.current) return;
      if (jump || !known.current) flow.current?.jump(box, radius);
      else flow.current?.move(box, radius);
      known.current = next;
    };
    place(cameByKey());
    const observer = new ResizeObserver(() => place(true));
    observer.observe(host);
    return () => observer.disconnect();
  });
  useEffect(() => () => flow.current?.end(), []);
  return (
    <svg ref={svg} className={css.drop} aria-hidden="true">
      <path />
    </svg>
  );
}

const SWELL = 190;

/**
 * La rive : le contenu, à droite, déborde sous la ligne choisie de la barre latérale. Quand le choix
 * change, le débordement se retire, voyage le long du bord comme une vague et regonfle à l'arrivée.
 */
export function Shore({ selector }: { selector: string }) {
  const svg = useRef<SVGSVGElement>(null);
  const wave = useRef<{ y: Spring; reach: Spring; stop?: () => void }>(undefined);
  useLayoutEffect(() => {
    const host = svg.current?.parentElement;
    const path = svg.current?.querySelector("path");
    if (!host || !path) return;
    const list = host.querySelector<HTMLElement>("[data-shore-list]");

    const measure = () => {
      const target = host.querySelector<HTMLElement>(selector);
      const row = target?.closest<HTMLElement>("[data-shore-row]") ?? target;
      if (!row) return undefined;
      const area = host.getBoundingClientRect();
      const box = row.getBoundingClientRect();
      // Une ligne qui sort de la partie visible de la liste se retire dans la rive.
      const within = list?.contains(row) ? list.getBoundingClientRect() : area;
      const shown = Math.min(box.bottom - within.top, within.bottom - box.top) / box.height;
      return {
        y: box.top + box.height / 2 - area.top,
        half: box.height / 2,
        edge: area.width,
        reach: (area.right - box.left) * Math.min(1, Math.max(0, shown)) ** 0.7,
      };
    };
    const draw = (state: NonNullable<typeof wave.current>, goal: ReturnType<typeof measure>) => {
      const half = goal?.half ?? 15;
      const edge = goal?.edge ?? host.clientWidth;
      const speed = Math.abs(state.y.speed);
      const reach = Math.max(0, state.reach.at / (1 + (speed / 520) ** 2));
      if (reach < 0.5) {
        path.removeAttribute("d");
        return;
      }
      const tip = Math.min(half, reach * 0.62);
      const low = Math.min(18, reach - tip);
      // Derrière la vague, la pente s'allonge.
      const pull = Math.min(46, speed * 0.045);
      const above = 18 + (state.y.speed > 0 ? pull : pull * 0.3);
      const below = 18 + (state.y.speed < 0 ? pull : pull * 0.3);
      const y = state.y.at;
      const left = edge - reach;
      path.setAttribute(
        "d",
        `M${edge} ${y - half - above}` +
          `C${edge} ${y - half - above * 0.36} ${edge - low * 0.36} ${y - half} ${edge - low} ${y - half}` +
          `H${left + tip}` +
          `C${left + tip * 0.4} ${y - half} ${left} ${y - half + tip * 0.4} ${left} ${y - half + tip}` +
          `V${y + half - tip}` +
          `C${left} ${y + half - tip * 0.4} ${left + tip * 0.4} ${y + half} ${left + tip} ${y + half}` +
          `H${edge - low}` +
          `C${edge - low * 0.36} ${y + half} ${edge} ${y + half + below * 0.36} ${edge} ${y + half + below}Z`,
      );
    };
    const place = (jump: boolean) => {
      const goal = measure();
      const state = (wave.current ??= {
        y: { at: goal?.y ?? 0, speed: 0 },
        reach: { at: goal?.reach ?? 0, speed: 0 },
      });
      state.stop?.();
      if (jump || isStill()) {
        if (goal) state.y = { at: goal.y, speed: 0 };
        state.reach = { at: goal?.reach ?? 0, speed: 0 };
        draw(state, goal);
        return;
      }
      // Rien n'était choisi : le débordement naît sur place.
      if (goal && state.reach.at < 1) state.y = { at: goal.y, speed: 0 };
      state.stop = animate((seconds) => {
        const y = pull(state.y, goal?.y ?? state.y.at, SWELL, seconds, 0.88);
        const reach = pull(state.reach, goal?.reach ?? 0, SWELL, seconds, 0.8);
        draw(state, goal);
        return y || reach;
      });
    };
    place(cameByKey());
    const follow = () => place(true);
    const observer = new ResizeObserver(follow);
    observer.observe(host);
    list?.addEventListener("scroll", follow, { passive: true });
    return () => {
      observer.disconnect();
      list?.removeEventListener("scroll", follow);
    };
  });
  useEffect(() => () => wave.current?.stop?.(), []);
  return (
    <svg ref={svg} className={css.shore} aria-hidden="true">
      <path />
    </svg>
  );
}

interface Falling {
  x: number;
  y: Spring;
  r: Spring;
  goal: Bead;
  held: HTMLElement;
}

const FALL = 210;

/**
 * Le courant : chaque élément `[data-bead]` du parent devient une goutte, enfilée sur un même filet
 * d'eau. Une étape de plus se détache de la précédente et descend jusqu'à sa place. Le parent est
 * positionné ; la valeur de `data-bead` identifie la goutte d'un rendu à l'autre, et son premier
 * enfant voyage avec elle.
 */
export function Stream() {
  const svg = useRef<SVGSVGElement>(null);
  const drops = useRef<Map<string, Falling>>(undefined);
  const stop = useRef<() => void>(undefined);
  useLayoutEffect(() => {
    const host = svg.current?.parentElement;
    const path = svg.current?.querySelector("path");
    if (!host || !path) return;
    const draw = () => {
      const beads = [...(drops.current?.values() ?? [])];
      path.setAttribute("d", stream(beads.map(({ x, y, r }) => ({ x, y: y.at, r: r.at }))));
      for (const { y, r, goal, held } of beads) {
        const away = Math.abs(y.at - goal.y) > 0.1 || Math.abs(r.at - goal.r) > 0.1;
        held.style.transform = away
          ? `translateY(${(y.at - goal.y).toFixed(2)}px) scale(${(r.at / goal.r).toFixed(3)})`
          : "";
      }
    };
    const place = () => {
      const known = drops.current;
      const area = host.getBoundingClientRect();
      const next = new Map<string, Falling>();
      // Un fil qu'on ouvre est déjà là, et rien ne bouge au clavier.
      const calm = !known?.size || isStill() || cameByKey();
      let above: Falling | undefined;
      for (const element of host.querySelectorAll<HTMLElement>("[data-bead]")) {
        const box = element.getBoundingClientRect();
        const goal = {
          x: box.left + box.width / 2 - area.left,
          y: box.top + box.height / 2 - area.top,
          r: box.width / 2,
        };
        const id = element.dataset.bead ?? "";
        const old = known?.get(id);
        // Une goutte connue suit sa ligne sans délai. Une nouvelle part de celle du dessus.
        const source = calm || old ? undefined : above;
        const moved = old ? goal.y - old.goal.y : 0;
        const drop: Falling = {
          x: goal.x,
          y: old
            ? { at: old.y.at + moved, speed: old.y.speed }
            : { at: source?.y.at ?? goal.y, speed: 0 },
          r: old?.goal.r === goal.r ? old.r : { at: source ? goal.r * 0.55 : goal.r, speed: 0 },
          goal,
          held: element.firstElementChild as HTMLElement,
        };
        next.set(id, drop);
        above = drop;
      }
      drops.current = next;
      draw();
      stop.current?.();
      stop.current = animate((seconds) => {
        let moving = false;
        for (const { y, r, goal } of next.values()) {
          if (pull(y, goal.y, FALL, seconds, 0.86)) moving = true;
          if (pull(r, goal.r, FALL, seconds, 0.7)) moving = true;
        }
        draw();
        return moving;
      });
    };
    place();
    const observer = new ResizeObserver(place);
    observer.observe(host);
    return () => observer.disconnect();
  });
  useEffect(() => () => stop.current?.(), []);
  return (
    <svg ref={svg} className={css.stream} aria-hidden="true">
      <path />
    </svg>
  );
}

interface Pour {
  from: Box;
  /** Mesurée à l'image suivante : la destination peut naître dans le même rendu. */
  to: () => Box | undefined;
  radius: number;
  /** Teintes de départ et d'arrivée, si la goutte change d'eau en route. */
  tint?: readonly [from: string, to: string] | undefined;
  onEnd?: (() => void) | undefined;
}

/** Une goutte de verre qui traverse la fenêtre, d'un bouton à une fenêtre ou d'une fenêtre à un onglet. */
export function pour({ from, to, radius, tint, onEnd }: Pour): () => void {
  if (isStill()) {
    onEnd?.();
    return () => undefined;
  }
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  svg.classList.add(css.pour ?? "");
  svg.setAttribute("aria-hidden", "true");
  svg.append(path);
  document.body.append(svg);
  const draw = (shape: string) => path.setAttribute("d", shape);
  draw(plain(from, Math.min(from.height / 2, 28)));
  const leave = () => {
    const fade = svg.animate(
      { opacity: [1, 0] },
      { duration: 140, easing: "ease", fill: "forwards" },
    );
    fade.onfinish = () => svg.remove();
  };
  let stop: (() => void) | undefined;
  if (tint) path.style.fill = tint[0];
  const frame = requestAnimationFrame(() => {
    const goal = to();
    if (tint) path.style.fill = tint[1];
    // Au retour, elle s'efface dès qu'elle touche le bouton : il reste visible.
    if (goal)
      stop = fly(
        from,
        goal,
        radius,
        draw,
        onEnd ? { landed: onEnd, ended: leave } : { landed: leave },
      );
    else {
      onEnd?.();
      leave();
    }
  });
  return () => {
    cancelAnimationFrame(frame);
    stop?.();
    svg.remove();
  };
}

export const boxOfElement = (element: Element | null | undefined): Box | undefined =>
  element?.isConnected ? boxOf(element.getBoundingClientRect()) : undefined;

/** Ce Mac et le serveur : deux gouttes, qui ne font plus qu'une quand la liaison existe. */
export function Pair({ joined }: { joined: boolean }) {
  const svg = useRef<SVGSVGElement>(null);
  const link = useRef<Spring>(undefined);
  useLayoutEffect(() => {
    const host = svg.current;
    const path = host?.querySelector("path");
    if (!host || !path) return;
    const state = (link.current ??= { at: joined && isStill() ? 100 : 0, speed: 0 });
    const draw = () => {
      const { width, height } = host.getBoundingClientRect();
      const radius = height / 2 - 4;
      path.setAttribute(
        "d",
        pair([62, height / 2], [width - 62, height / 2], radius, Math.max(0, state.at / 100)),
      );
    };
    draw();
    const observer = new ResizeObserver(draw);
    observer.observe(host);
    const goal = joined ? 100 : 0;
    const stop = animate((seconds) => {
      if (isStill()) state.at = goal;
      const moving = pull(state, goal, 62, seconds, 0.72);
      draw();
      return moving;
    });
    return () => {
      stop();
      observer.disconnect();
    };
  }, [joined]);
  return (
    <svg ref={svg} className={css.pair} data-joined={joined || undefined} aria-hidden="true">
      <path />
    </svg>
  );
}

/** Une goutte vivante, le temps qu'une session s'éveille. */
export function Waking({ icon, label }: { icon: ReactNode; label: string }) {
  const svg = useRef<SVGSVGElement>(null);
  useEffect(() => {
    const [halo, body] = svg.current?.querySelectorAll("path") ?? [];
    if (!halo || !body) return;
    const shape = (time: number) => {
      halo.setAttribute("d", living(90, 90, 62, time * 0.8 + 2, 1.7));
      body.setAttribute("d", living(90, 90, 46, time, 1));
    };
    shape(0);
    if (isStill()) return;
    let time = 0;
    return animate((seconds) => {
      time += seconds;
      shape(time);
      return true;
    });
  }, []);
  return (
    <div className={css.waking} role="status">
      <div data-waking>
        <svg ref={svg} viewBox="0 0 180 180" aria-hidden="true">
          <path className={css.halo} />
          <path className={css.body} />
        </svg>
        {icon}
      </div>
      <p>{label}</p>
    </div>
  );
}

/** La même goutte, en petit, à côté de ce qui travaille. Tout en CSS : il peut y en avoir dix. */
export function Pulse({ size = 18 }: { size?: number }) {
  return <i className={css.pulse} style={{ width: size, height: size }} aria-hidden="true" />;
}
