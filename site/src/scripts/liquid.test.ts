import assert from "node:assert/strict";
import { test } from "node:test";
import { body, bridge, neck, thickness, weave } from "./liquid.ts";

/** Aire signée d'un tracé, arcs approchés par leur corde : seul le signe compte ici. */
function turn(path: string) {
  const points = [...path.matchAll(/([MLHVA])([^MLHVAZ]*)/g)].reduce<[number, number][]>(
    (all, [, kind, raw]) => {
      const values = raw.trim().split(/\s+/).map(Number);
      const [x, y] = all.at(-1) ?? [0, 0];
      if (kind === "H") all.push([values[0], y]);
      else if (kind === "V") all.push([x, values[0]]);
      else all.push([values.at(-2) as number, values.at(-1) as number]);
      return all;
    },
    [],
  );
  return points.reduce((sum, [x, y], index) => {
    const [nextX, nextY] = points[(index + 1) % points.length];
    return sum + x * nextY - nextX * y;
  }, 0);
}

test("les cases et les cols tournent dans le même sens, sans quoi leur union aurait des trous", () => {
  const box = body({ x: 0, y: 0, width: 200, height: 120 }, [20, 20, 0, 20]);
  assert.ok(turn(box) > 0);
  assert.ok(turn(neck(0, 0, 14, 96, true)) > 0);
  assert.ok(turn(neck(0, 0, 14, 96, false)) > 0);
  const one = { x: 0, y: 0, width: 200, height: 120 };
  const under = { x: 0, y: 134, width: 200, height: 120 };
  const beside = { x: 214, y: 0, width: 200, height: 120 };
  assert.ok(turn(bridge(one, under, 100, 40, true)) > 0);
  assert.ok(turn(bridge(one, beside, 60, 40, false)) > 0);
});

test("un col naît d'un filet et ne se croise jamais", () => {
  const one = { x: 0, y: 0, width: 90, height: 400 };
  const two = { x: 104, y: 0, width: 90, height: 400 };
  assert.equal(bridge(one, two, 300, 0.4, false), "");
  // Ses deux bouts ronds, de rayon 7, laissent exactement l'épaisseur demandée.
  assert.equal(
    bridge(one, two, 300, 2, false),
    "M89 292H90A7 7 0 0 0 104 292H105V308H104A7 7 0 0 0 90 308H89Z",
  );
});

test("un col garde une épaisseur positive aux tailles du site", () => {
  assert.ok(thickness(14, 96) > 60);
  assert.ok(thickness(8, 50) > 30);
});

test("un col couvre le coin des deux cases qu'il relie et s'arrête à leurs bords", () => {
  const path = neck(107, 107, 14, 80, true);
  assert.match(path, /^M20 20L100 20A94 94 0 0 0 194 114L194 194L114 194A94 94 0 0 0 20 100Z$/);
});

test("le mur a une place par logo et relie chaque croisement une fois", () => {
  for (const [columns, rows] of [
    [11, 5],
    [5, 11],
  ]) {
    const { net, drops, width, height } = weave(columns, rows, 100, 8);
    const pieces = net.split("Z").length - 1;
    assert.equal(drops.length + pieces - (columns - 1) * (rows - 1), 55);
    assert.equal(width, columns * 108 - 8);
    assert.equal(height, rows * 108 - 8);
  }
});
