/**
 * Le relais entre les cases : une seule petite vue joue à la fois, puis passe la main à la suivante.
 * Une case joue tant qu'elle porte `data-playing` ; son dessin et ses durées sont dans la feuille de style.
 */

/** La prochaine case à jouer, dans l'ordre, parmi celles qu'on voit. */
export function after<T>(order: readonly T[], seen: ReadonlySet<T>, current: T | undefined) {
  const start = current === undefined ? -1 : order.indexOf(current);
  for (let step = 1; step <= order.length; step++) {
    const next = order[(start + step) % order.length];
    if (seen.has(next)) return next;
  }
  return undefined;
}

type Actions = Record<string, () => void> & { tick: () => void };

export function relay(stage: HTMLElement, actions: Actions) {
  const cells = [...stage.querySelectorAll<HTMLElement>("[data-play]")];
  // L'ordre de lecture à l'écran, pas celui du code.
  const order = () =>
    [...cells].sort((one, two) => one.offsetTop - two.offsetTop || one.offsetLeft - two.offsetLeft);
  const name = (cell?: HTMLElement) => cell?.dataset.flow ?? "";
  const seen = new Set<HTMLElement>();
  const left = new Set<string>();
  const ends = new Map<HTMLElement, number>();
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  let current: HTMLElement | undefined;
  let next = 0;

  const stop = (cell: HTMLElement) => {
    clearTimeout(ends.get(cell));
    ends.delete(cell);
    delete cell.dataset.playing;
  };

  const play = (cell: HTMLElement) => {
    const lasts = Number(cell.dataset.play);
    clearTimeout(next);
    // La même deux fois de suite, seule à l'écran : elle souffle entre les deux.
    const again = cell === current;
    current = cell;
    stop(cell);
    next = window.setTimeout(
      () => {
        cell.dataset.playing = "";
        if (!left.has(name(cell))) actions[name(cell)]?.();
        ends.set(
          cell,
          window.setTimeout(() => stop(cell), lasts),
        );
        next = window.setTimeout(advance, lasts - 250);
      },
      again ? 2400 : 0,
    );
  };

  const advance = () => {
    clearTimeout(next);
    next = 0;
    if (calm.matches || document.hidden) return;
    const cell = after(order(), seen, current);
    if (cell) play(cell);
  };

  const watch = new IntersectionObserver(
    (entries) => {
      for (const { target, isIntersecting } of entries) {
        const cell = target as HTMLElement;
        if (isIntersecting) {
          seen.add(cell);
          cell.dataset.seen = "";
        } else {
          seen.delete(cell);
          stop(cell);
        }
      }
      if (!seen.size) (clearTimeout(next), (next = 0));
      else if (!next) advance();
    },
    { threshold: 0.6 },
  );
  for (const cell of cells) {
    watch.observe(cell);
    cell.addEventListener("pointerenter", ({ pointerType }) => {
      if (pointerType === "mouse" && !calm.matches && cell !== current) play(cell);
    });
  }
  stage.dataset.live = "";

  window.setInterval(() => seen.size && !calm.matches && !document.hidden && actions.tick(), 1000);
  document.addEventListener("visibilitychange", advance);
  calm.addEventListener("change", () => {
    cells.forEach(stop);
    advance();
  });

  return {
    /** Le nom de la case qui joue, si elle appartient à une paire. */
    current: () => (current && current.dataset.playing !== undefined ? name(current) : ""),
    /** On y a touché : elle ne bouge plus toute seule. */
    leave: (cell: string) => left.add(cell),
  };
}
