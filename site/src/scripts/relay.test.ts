import assert from "node:assert/strict";
import { test } from "node:test";
import { after } from "./relay.ts";

const order = ["question", "limits", "agents", "keys"];

test("le relais passe à la case visible suivante et revient au début", () => {
  assert.equal(after(order, new Set(order), undefined), "question");
  assert.equal(after(order, new Set(order), "question"), "limits");
  assert.equal(after(order, new Set(order), "keys"), "question");
  assert.equal(after(order, new Set(["agents"]), "question"), "agents");
});

test("une case sortie de l'écran est sautée, une seule case se relaie elle-même", () => {
  assert.equal(after(order, new Set(["limits", "keys"]), "limits"), "keys");
  assert.equal(after(order, new Set(["limits"]), "limits"), "limits");
  assert.equal(after(order, new Set<string>(), "limits"), undefined);
});
