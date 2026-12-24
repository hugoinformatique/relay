import assert from "node:assert/strict";
import test from "node:test";
import { beam } from "./glyphs.ts";

const mac = [100, 50] as const;
const server = [500, 90] as const;

test("la lumière part du Mac éteinte, puis s'y allume", () => {
  assert.deepEqual(beam(0, mac, server), [100, 50, 0]);
  const [x, , warm] = beam(1200, mac, server);
  assert.equal(x, 100);
  assert.equal(warm, 1);
});

test("elle passe au serveur sans s'éteindre et y reste plus longtemps", () => {
  const steps = Array.from({ length: 83 }, (_, index) => beam(index * 100, mac, server));
  const moving = steps.filter(([x]) => x > 100 && x < 500);
  assert.ok(moving.length > 10);
  assert.ok(moving.every(([, , warm]) => warm === 1));
  const on = (spot: number) => steps.filter(([x, , warm]) => x === spot && warm > 0.5).length;
  assert.ok(on(500) > on(100));
});

test("le tour suivant repart du Mac", () => {
  assert.deepEqual(beam(8200, mac, server), beam(0, mac, server));
});
