import assert from "node:assert/strict";
import { test } from "node:test";
import { bridge } from "./goo.ts";

test("le col se place dans la largeur commune", () => {
  const talk = { x: 0, y: 0, width: 1000, height: 300 };
  const field = { x: 60, y: 334, width: 600, height: 76 };
  assert.deepEqual(bridge(talk, field, 0.25), [210, 300, 210, 334]);
});
