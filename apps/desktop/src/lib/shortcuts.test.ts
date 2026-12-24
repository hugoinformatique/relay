import { describe, expect, it } from "vitest";
import { isAppShortcut } from "./shortcuts";

const press = (key: string, held: KeyboardEventInit = {}, code = "") =>
  isAppShortcut(new KeyboardEvent("keydown", { key, code, ...held }));
const app = { ctrlKey: true, shiftKey: true };

// jsdom ne se présente pas comme un Mac : les raccourcis y sont en Ctrl+Maj.
describe("raccourcis de l'app", () => {
  it("laisse au terminal les touches dont il a besoin", () => {
    expect(press("c", { ctrlKey: true })).toBeNull();
    expect(press("w", { ctrlKey: true })).toBeNull();
    expect(press("Tab")).toBeNull();
    expect(press("Tab", { shiftKey: true })).toBeNull();
    expect(press("t", { ...app, altKey: true })).toBeNull();
  });

  it("reconnaît les siennes", () => {
    expect(press("K", app)).toBe("palette");
    expect(press("Tab", { ctrlKey: true })).toBe("next");
    expect(press("Tab", app)).toBe("previous");
  });

  it("lit les chiffres sur la touche physique, AZERTY compris", () => {
    expect(press("&", app, "Digit1")).toBe("tab-1");
    expect(press("à", app, "Digit0")).toBeNull();
  });
});
