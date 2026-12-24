import assert from "node:assert/strict";
import { test } from "node:test";
import { MARGIN, pool, REACH } from "./pool.ts";

const far = { x: 0, y: 0, on: false };
const run = (
  water: ReturnType<typeof pool>,
  seconds: number,
  scroll = 0,
  touch = far,
  from = 0,
) => {
  for (let frame = 0; frame < seconds * 60; frame++)
    water.flow(1 / 60, from + frame / 60, scroll, touch);
};

test("au repos, le mur liquide a exactement la place du mur dessiné", () => {
  const water = pool(5, 11, 100, 8);
  assert.deepEqual([water.width, water.height], [532, 1180]);
  assert.deepEqual([...water.cells.slice(0, 6)], [50, 50, 50, 158, 50, 50]);
  assert.deepEqual([...water.knots.slice(0, 2)], [104, 104]);
  run(water, 3, 4000);
  water.rest();
  assert.ok(water.offset.every((value) => value === 0));
});

test("les cases bougent sans jamais sortir de leur place, même secouées", () => {
  const water = pool(5, 11, 100, 8);
  run(water, 6);
  assert.ok(water.offset.some((value) => Math.abs(value) > 2));
  for (const scroll of [20000, -20000, 20000])
    run(water, 0.4, scroll, { x: 266, y: 590, on: true });
  assert.ok(water.offset.every((value) => Number.isFinite(value) && Math.abs(value) <= REACH));
});

test("un rond du bord ne dépasse pas du canevas, même sous le doigt", () => {
  const oval = 1.9;
  for (const [columns, rows] of [
    [11, 5],
    [5, 11],
  ]) {
    const water = pool(columns, rows, 100, 8);
    let out = 0;
    for (let frame = 0; frame < 60 * 60; frame++) {
      // Un doigt qui longe le bord gauche, là où la page est la plus étroite.
      const touch = { x: 20, y: (frame * 2) % water.height, on: frame % 240 < 180 };
      water.flow(1 / 60, frame / 60, 0, touch);
      for (let index = 0; index < 55; index++) {
        const [x, , round] = water.cells.slice(index * 3, index * 3 + 3);
        if (((index % columns) + Math.floor(index / columns)) % 2 === 0) continue;
        out = Math.max(out, round + oval - x, x + round + oval - water.width);
      }
    }
    assert.ok(out <= MARGIN, `dépasse de ${out.toFixed(1)}`);
  }
});

test("la nappe garde toujours un col entre deux ronds voisins", () => {
  const water = pool(11, 5, 100, 8);
  let thin = Infinity;
  for (let frame = 0; frame < 60 * 40; frame++) {
    water.flow(1 / 60, frame / 60, 0, far);
    for (let index = 1; index + 12 < 55; index += 2) {
      if (index % 11 === 10) continue;
      const one = index * 3;
      const two = (index + 12) * 3;
      const apart = Math.hypot(
        water.cells[one] - water.cells[two],
        water.cells[one + 1] - water.cells[two + 1],
      );
      thin = Math.min(thin, apart - water.cells[one + 2] - water.cells[two + 2] - 16 - 4.4);
    }
  }
  assert.ok(thin > 8, `col de ${thin.toFixed(1)} au plus mince`);
});

test("sous le doigt, le rond gonfle et ses voisins s'écartent, puis tout revient", () => {
  const water = pool(5, 11, 100, 8);
  const calm = pool(5, 11, 100, 8);
  const touch = { x: 158, y: 50, on: true };
  run(water, 1, 0, touch);
  run(calm, 1);
  assert.ok(water.cells[5] - calm.cells[5] > 5);
  assert.ok(water.offset[3 * 2] - calm.offset[3 * 2] > 0);
  run(water, 5, 0, { ...touch, on: false }, 1);
  run(calm, 5, 0, far, 1);
  assert.ok(Math.abs(water.cells[5] - calm.cells[5]) < 0.1);
});
