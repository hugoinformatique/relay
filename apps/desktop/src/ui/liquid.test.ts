import { describe, expect, it } from "vitest";
import { shore, stream } from "./liquid";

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

describe("rive", () => {
  const row = { half: 16, reach: 262, edge: 270, speed: 0 };
  const lowest = (path: string) => Number(/ ([\d.]+)Z$/.exec(path)?.[1]);

  it("garde sa pente et le coin du contenu loin du bas", () => {
    const { path, corner } = shore({ ...row, y: 300, floor: 700 });
    expect(lowest(path)).toBe(300 + 16 + 18);
    expect(corner).toBeGreaterThan(30);
  });

  it("finit au ras de la fenêtre sous la dernière ligne, sans coin qui la coupe", () => {
    const { path, corner } = shore({ ...row, y: 676, floor: 700 });
    expect(lowest(path)).toBe(700);
    expect(corner).toBe(0);
  });

  it("ne laisse jamais le coin mordre sur la pente", () => {
    for (let y = 560; y <= 684; y += 4) {
      const { path, corner } = shore({ ...row, y, floor: 700 });
      expect(lowest(path)).toBeLessThanOrEqual(700);
      expect(700 - Math.min(30, corner)).toBeGreaterThanOrEqual(lowest(path));
    }
  });

  it("n'ouvre le coin qu'avec la vague", () => {
    expect(shore({ ...row, reach: 4, y: 676, floor: 700 }).corner).toBeGreaterThan(30);
  });
});
