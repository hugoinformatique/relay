import assert from "node:assert/strict";
import { test } from "node:test";
import { bridge } from "./goo.ts";

test("côte à côte, le col est à la hauteur que les deux blocs partagent", () => {
  const mac = { x: 0, y: 0, width: 500, height: 280 };
  const server = { x: 540, y: 60, width: 460, height: 260 };
  assert.deepEqual(bridge(mac, server), [500, 170, 540, 170]);
});

test("empilés, le col se place dans la largeur commune", () => {
  const talk = { x: 0, y: 0, width: 1000, height: 300 };
  const field = { x: 60, y: 334, width: 600, height: 76 };
  assert.deepEqual(bridge(talk, field, 0.25), [210, 300, 210, 334]);
});
