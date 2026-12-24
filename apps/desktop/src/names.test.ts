import { expect, it } from "vitest";

/** Le disque d'un Mac ignore la casse : `./Eau` y trouverait `eau.ts` avant `Eau.tsx`. */
it("deux modules ne se distinguent jamais par la seule casse", () => {
  const files = Object.keys(import.meta.glob(["./**/*.{ts,tsx}", "../tests/**/*.ts"]));
  expect(files.length).toBeGreaterThan(50);
  const seen = new Map<string, string>();
  const clashes = files.flatMap((file) => {
    const name = file.replace(/\.tsx?$/, "").toLowerCase();
    const other = seen.get(name);
    seen.set(name, file);
    return other ? [`${other} / ${file}`] : [];
  });
  expect(clashes).toEqual([]);
});
