import { expect, test } from "vitest";
import { sizeOf, understand } from "./sizing";

test("la taille suit le nombre de projets et ce qu'ils font tourner", () => {
  const plan = { projects: "one", database: false, browser: false } as const;
  expect(sizeOf(plan)).toBe(4);
  expect(sizeOf({ ...plan, database: true })).toBe(8);
  expect(sizeOf({ ...plan, projects: "few" })).toBe(8);
  expect(sizeOf({ ...plan, projects: "few", database: true })).toBe(16);
  expect(sizeOf({ ...plan, projects: "many" })).toBe(16);
  expect(sizeOf({ projects: "many", database: true, browser: true })).toBe(32);
});

test("une description se comprend avec ou sans accents", () => {
  expect(understand("Trois petits sites et une base de données")).toMatchObject({
    projects: "few",
    database: true,
  });
  expect(understand("une dizaine d'idées, 12 projets sous Docker, tests e2e")).toMatchObject({
    projects: "many",
    database: true,
    browser: true,
  });
  expect(understand("faire tourner un modèle d’IA en local").gpu).toBe(true);
  expect(understand("Un site vitrine pour mon atelier")).toEqual({ gpu: false });
});
