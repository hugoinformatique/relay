import { describe, expect, it } from "vitest";
import { stream } from "./liquid";

const beads = [
  { x: 20, y: 16, r: 13 },
  { x: 20, y: 53, r: 13 },
  { x: 20, y: 200, r: 20 },
];

describe("courant", () => {
  it("relie toutes les gouttes d'un seul contour fermé", () => {
    const path = stream(beads);
    expect(path.match(/M/g)).toHaveLength(1);
    expect(path.endsWith("Z")).toBe(true);
    expect(path).not.toMatch(/NaN|Infinity|undefined/);
  });

  it("dessine une goutte seule, et rien sans goutte", () => {
    expect(stream(beads.slice(0, 1))).toMatch(/^M 20 3 A 13 13 .* 20 29 A .*Z$/);
    expect(stream([])).toBe("");
  });

  it("reste régulier quand une goutte naît dans la précédente", () => {
    const born = stream([...beads.slice(0, 1), { x: 20, y: 16, r: 7 }]);
    expect(born).not.toMatch(/NaN|Infinity/);
    // Encore plus petite que le filet : elle ne compte pas.
    expect(stream([...beads.slice(0, 1), { x: 20, y: 16, r: 0 }])).toBe(stream(beads.slice(0, 1)));
  });
});
