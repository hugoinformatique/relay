import { beforeEach, expect, it } from "vitest";
import { cameByKey } from "./press";

const root = document.documentElement;
const key = (target: EventTarget, init: KeyboardEventInit) =>
  target.dispatchEvent(new KeyboardEvent("keydown", { bubbles: true, ...init }));

beforeEach(() => {
  document.body.innerHTML = "<button>Ouvrir</button><input>";
  document.body.dispatchEvent(new Event("pointerdown", { bubbles: true }));
});

it("montre l'anneau de focus au clavier, pas à la souris ni en écrivant", () => {
  const input = document.querySelector("input");
  const button = document.querySelector("button");
  if (!input || !button) throw new Error("page de test incomplète");
  expect(root.hasAttribute("data-pointer")).toBe(true);
  key(input, { key: "a" });
  expect(cameByKey()).toBe(true);
  expect(root.hasAttribute("data-pointer")).toBe(true);
  key(input, { key: "Tab" });
  expect(root.hasAttribute("data-pointer")).toBe(false);
  button.dispatchEvent(new Event("pointerdown", { bubbles: true }));
  expect(root.hasAttribute("data-pointer")).toBe(true);
  key(button, { key: "ArrowDown" });
  expect(root.hasAttribute("data-pointer")).toBe(false);
});
