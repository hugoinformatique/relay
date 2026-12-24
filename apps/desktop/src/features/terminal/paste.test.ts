import { expect, test } from "vitest";
import { pasted } from "./paste";

test("un collage ne peut ni se fermer seul ni envoyer de séquence", () => {
  expect(pasted("texte\u001b[201~\rrm -rf x\r")).toBe("texte[201~\rrm -rf x\r");
  expect(pasted("a\u009b201~b\u0003\u007f")).toBe("a201~b");
  expect(pasted("é 日本\tdeux\r\nlignes 👍")).toBe("é 日本\tdeux\r\nlignes 👍");
});
