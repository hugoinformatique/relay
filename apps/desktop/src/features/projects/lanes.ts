import type { Schemas } from "@/lib/api";

type Graph = Schemas["Graph"];
type GraphCommit = Schemas["GraphCommit"];

/** Couleur d'une branche : la vôtre, la principale, les autres, et celles qui n'existent plus. */
export type Tint = "current" | "main" | "past" | `other-${1 | 2 | 3 | 4}`;

/** Un trait dans une ligne : du haut au point, du point au bas, ou de haut en bas. */
export interface Line {
  from: number;
  to: number;
  part: "above" | "below" | "through";
  tint: Tint;
  /** Vers le travail pas encore enregistré. */
  soft?: boolean;
}

export interface Row {
  /** Absent pour le travail en cours, qui n'est pas encore un commit. */
  item?: GraphCommit;
  lane: number;
  tint: Tint;
  lines: Line[];
}

const OTHERS = 4;

/**
 * À qui appartient chaque commit. Le tronc prend d'abord les siens : une branche ne commence qu'à
 * l'endroit où elle s'en écarte, et garde sa couleur jusque-là.
 */
function owners({ commits, head }: Graph): Map<string, Tint> {
  const known = new Map(commits.map((item) => [item.commit.hash, item]));
  const owned = new Map<string, Tint>();
  const claim = (start: string | undefined, tint: Tint) => {
    for (let at = start; at && known.has(at) && !owned.has(at); at = known.get(at)?.parents[0])
      owned.set(at, tint);
  };
  const tips = commits.flatMap(({ commit, refs }) =>
    refs.map((ref) => ({ ...ref, at: commit.hash })),
  );
  const trunk = tips.filter((tip) => tip.main);
  const onTrunk = trunk.some((tip) => tip.current);
  // En retard sur `origin/main`, on est toujours sur le tronc.
  for (const tip of trunk) claim(tip.at, onTrunk ? "current" : "main");
  claim(head ?? undefined, "current");
  // Par nom : une branche garde sa couleur quand une autre avance.
  const others = tips
    .filter((tip) => !tip.main && !tip.current && !owned.has(tip.at))
    .sort((a, b) => (a.name < b.name ? -1 : 1));
  others.forEach((tip, index) => claim(tip.at, `other-${((index % OTHERS) + 1) as 1 | 2 | 3 | 4}`));
  return owned;
}

/**
 * Place chaque commit dans un couloir. Le dossier du projet tient le premier ; une branche en prend un
 * quand elle s'écarte et le rend quand elle rejoint la sienne.
 */
export function draw(graph: Graph, dirty: boolean): { rows: Row[]; lanes: number } {
  const owned = owners(graph);
  const tintOf = (hash: string) => owned.get(hash) ?? "past";
  const slots: ({ hash: string; tint: Tint; soft?: boolean } | undefined)[] = [];
  const rows: Row[] = [];
  let lanes = 1;
  let reached = !graph.commits.some(({ commit }) => commit.hash === graph.head);
  const free = () => {
    let lane = reached ? 0 : 1;
    while (slots[lane]) lane++;
    return lane;
  };

  if (dirty && graph.head && !reached) {
    const tint = tintOf(graph.head);
    slots[0] = { hash: graph.head, tint, soft: true };
    rows.push({ lane: 0, tint, lines: [{ from: 0, to: 0, part: "below", tint, soft: true }] });
  }
  for (const item of graph.commits) {
    const { hash } = item.commit;
    const awaited = slots.findIndex((slot) => slot?.hash === hash);
    const lane = hash === graph.head ? 0 : awaited >= 0 ? awaited : free();
    if (hash === graph.head) reached = true;
    const tint = tintOf(hash);
    const lines: Line[] = [];
    slots.forEach((slot, from) => {
      if (!slot) return;
      const { soft } = slot;
      const line = { from, tint: slot.tint, ...(soft && { soft }) };
      if (slot.hash === hash) {
        lines.push({ ...line, to: lane, part: "above" });
        slots[from] = undefined;
      } else lines.push({ ...line, to: from, part: "through" });
    });
    item.parents.forEach((parent, index) => {
      // La suite de la branche reste dans son couloir ; ce qu'elle a absorbé vient d'un autre.
      const line = {
        from: lane,
        tint: index === 0 ? tint : tintOf(parent),
        part: "below" as const,
      };
      const joined = slots.findIndex((slot) => slot?.hash === parent);
      if (index > 0 && joined >= 0) {
        lines.push({ ...line, to: joined });
        return;
      }
      const to = index === 0 ? lane : free();
      slots[to] = { hash: parent, tint: line.tint };
      lines.push({ ...line, to });
    });
    lanes = Math.max(lanes, lane + 1, slots.length);
    rows.push({ item, lane, tint, lines });
  }
  return { rows, lanes };
}

/** Le trait, dans une ligne de hauteur `height` dont le point est au milieu. */
export function trace(
  { from, to, part }: Line,
  x: (lane: number) => number,
  height: number,
): string {
  const middle = height / 2;
  if (part === "through") return `M${x(from)} 0V${height}`;
  const [top, bottom] = part === "above" ? [0, middle] : [middle, height];
  if (from === to) return `M${x(from)} ${top}V${bottom}`;
  const bend = (bottom - top) * 0.62;
  return `M${x(from)} ${top}C${x(from)} ${top + bend} ${x(to)} ${bottom - bend} ${x(to)} ${bottom}`;
}

/** Branches à nommer sur un commit : `origin/main` se tait quand `main` en est au même point. */
export function named(item: GraphCommit): GraphCommit["refs"] {
  const local = new Set(item.refs.filter((ref) => !ref.remote).map((ref) => ref.name));
  return item.refs.filter((ref) => !ref.remote || !local.has(ref.name.replace(/^[^/]+\//, "")));
}
