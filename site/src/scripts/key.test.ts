import assert from "node:assert/strict";
import { test } from "node:test";
import { BEAT, LANDED, notch, turn } from "./key.ts";

test("avant le premier coup, la clé est pleine et froide", () => {
  assert.deepEqual(notch(0), [0, 0, 0]);
});

test("une entaille va à fond, perd sa goutte et refroidit", () => {
  assert.deepEqual(notch(3000), [1, 1, 0]);
});

test("l'entaille ne se rebouche jamais en route", () => {
  let before = 0;
  for (let ms = 0; ms <= 1000; ms += 20) {
    const [cut] = notch(ms);
    assert.ok(cut >= before);
    before = cut;
  }
});

test("le réglage s'éclaire quand la goutte arrive en bas, avant qu'elle ne disparaisse", () => {
  const [, drop] = notch(LANDED);
  assert.ok(drop > 0.6 && drop < 1);
});

test("les entailles se chevauchent : la suivante part avant la fin de la précédente", () => {
  assert.ok(notch(BEAT)[1] < 1);
});

test("le tour de clé ramène la clé dans sa position de départ", () => {
  assert.equal(turn(0), 0);
  assert.ok(Math.abs(turn(1500) - Math.PI * 2) < 1e-9);
  assert.equal(turn(9000), turn(1500));
});
