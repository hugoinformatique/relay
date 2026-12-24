import { describe, expect, it } from "vitest";
import type { Schemas } from "@/lib/api";
import { draw, named, trace } from "./lanes";

type Ref = Partial<Schemas["GraphRef"]> & { name: string };

const commit = (hash: string, parents: string[], ...refs: Ref[]): Schemas["GraphCommit"] => ({
  commit: { hash, short_hash: hash, subject: hash, author: "Camille", committed_at_ms: 0 },
  parents,
  refs: refs.map((ref) => ({
    remote: false,
    current: false,
    main: false,
    worktree: false,
    ...ref,
  })),
});

/** `1>0 above` : le trait va du couloir 1 au couloir 0, jusqu'au point. */
const lines = (row: ReturnType<typeof draw>["rows"][number] | undefined) =>
  row?.lines.map(({ from, to, part, tint }) => `${from}>${to} ${part} ${tint}`);

describe("le dessin des branches", () => {
  it("garde le dossier dans le premier couloir et fait partir les autres du tronc", () => {
    const { rows, lanes } = draw(
      {
        head: "mine",
        others: 0,
        commits: [
          commit("agent", ["base"], { name: "agent", worktree: true }),
          commit("mine", ["base"], { name: "mine", current: true }),
          commit("base", ["old"], { name: "main", main: true }),
          commit("old", []),
        ],
      },
      false,
    );
    expect(lanes).toBe(2);
    expect(rows.map(({ lane, tint }) => [lane, tint])).toEqual([
      [1, "other-1"],
      [0, "current"],
      [0, "main"],
      [0, "main"],
    ]);
    // Rien au-dessus de la branche du dossier : elle n'a pas encore commencé.
    expect(lines(rows[0])).toEqual(["1>1 below other-1"]);
    expect(lines(rows[2])).toEqual(["0>0 above current", "1>0 above other-1", "0>0 below main"]);
    expect(lines(rows[3])).toEqual(["0>0 above main"]);
  });

  it("fait revenir une branche fusionnée, et la grise si elle n'existe plus", () => {
    const { rows, lanes } = draw(
      {
        head: "merge",
        others: 0,
        commits: [
          commit("merge", ["a", "side"], { name: "main", main: true, current: true }),
          commit("side", ["root"]),
          commit("a", ["root"]),
          commit("root", []),
        ],
      },
      false,
    );
    expect(lanes).toBe(2);
    expect(lines(rows[0])).toEqual(["0>0 below current", "0>1 below past"]);
    expect(rows[1]).toMatchObject({ lane: 1, tint: "past" });
    expect(lines(rows[3])).toEqual(["0>0 above current", "1>0 above past"]);
  });

  it("montre le travail en cours au-dessus de sa branche, même quand une autre est plus récente", () => {
    const { rows } = draw(
      {
        head: "mine",
        others: 0,
        commits: [
          commit("other", ["mine"], { name: "other" }),
          commit("mine", [], { name: "mine", current: true }),
        ],
      },
      true,
    );
    expect(rows[0]?.item).toBeUndefined();
    expect(rows[1]).toMatchObject({ lane: 1 });
    expect(rows[1]?.lines).toContainEqual({
      from: 0,
      to: 0,
      part: "through",
      tint: "current",
      soft: true,
    });
  });

  it("rend les couloirs libérés et laisse ouverte une branche plus longue que la liste", () => {
    const { rows, lanes } = draw(
      {
        head: "m2",
        others: 0,
        commits: [
          commit("m2", ["m1", "s2"], { name: "main", main: true, current: true }),
          commit("s2", ["m1"]),
          commit("m1", ["m0", "s1"]),
          commit("s1", ["m0"]),
        ],
      },
      false,
    );
    expect(lanes).toBe(2);
    expect(lines(rows.at(-1))).toEqual(["0>0 through current", "1>1 above past", "1>1 below past"]);
  });

  it("reste sur le tronc quand il est seulement en retard", () => {
    const { rows } = draw(
      {
        head: "here",
        others: 0,
        commits: [
          commit("there", ["here"], { name: "origin/main", main: true, remote: true }),
          commit("here", [], { name: "main", main: true, current: true }),
        ],
      },
      false,
    );
    expect(rows.map(({ lane, tint }) => [lane, tint])).toEqual([
      [1, "current"],
      [0, "current"],
    ]);
  });
});

it("un trait finit toujours sur le point ou sur le bord de la ligne", () => {
  const x = (lane: number) => lane * 10;
  expect(trace({ from: 1, to: 1, part: "through", tint: "main" }, x, 40)).toBe("M10 0V40");
  expect(trace({ from: 2, to: 0, part: "above", tint: "main" }, x, 40)).toMatch(/^M20 0C.* 0 20$/);
  expect(trace({ from: 0, to: 2, part: "below", tint: "main" }, x, 40)).toMatch(/^M0 20C.* 20 40$/);
});

it("la branche distante se tait quand la locale en est au même point", () => {
  const both = commit("a", [], { name: "main" }, { name: "origin/main", remote: true });
  expect(named(both).map((ref) => ref.name)).toEqual(["main"]);
  const alone = commit("a", [], { name: "origin/main", remote: true });
  expect(named(alone).map((ref) => ref.name)).toEqual(["origin/main"]);
});
