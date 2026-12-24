import assert from "node:assert/strict";
import { test } from "node:test";
import { ease, levels, onward } from "./vessels.ts";

test("la lumière va au bout de la ligne puis revient, toujours chez une voisine", () => {
  let [open, way] = [0, 1 as 1 | -1];
  const path = [open];
  for (let step = 0; step < 14; step++) {
    const move = onward(open, way, 8);
    assert.equal(Math.abs(move.next - open), 1);
    [open, way] = [move.next, move.way];
    path.push(open);
  }
  assert.deepEqual(path, [0, 1, 2, 3, 4, 5, 6, 7, 6, 5, 4, 3, 2, 1, 0]);
});

test("une seule case est pleine, la suivante s'arrête à mi-hauteur", () => {
  assert.deepEqual(levels(4, 1, 2, 0), [0, 1, 0.14, 0]);
  assert.ok(levels(4, 1, 2, 5)[2] < 0.43);
  assert.deepEqual(levels(4, 1, -1, 1), [0, 1, 0, 0]);
  assert.deepEqual(levels(4, 1, -1, 0, 3), [0, 1, 0, 0.2]);
});

test("le mouvement ne dépend pas de la cadence de l'écran", () => {
  let fast = 0;
  let slow = 0;
  for (let frame = 0; frame < 12; frame++) fast = ease(fast, 1, 1 / 120, 0.2);
  for (let frame = 0; frame < 3; frame++) slow = ease(slow, 1, 1 / 30, 0.2);
  assert.ok(Math.abs(fast - slow) < 1e-9);
});
