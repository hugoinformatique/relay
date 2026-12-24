import { expect, test } from "vitest";
import type { Port, Project } from "@/lib/api";
import { appsOf, placeOf } from "./ports";

const project = { id: "p1", name: "site", path: "/srv/site" } as Project;
const app = (port: number, folder: string, branch: string | null, page = true): Port => ({
  port,
  host: "127.0.0.1",
  program: "node",
  project_id: "p1",
  folder,
  branch,
  page,
});

test("le dossier principal d'abord, puis chaque copie, la page avant l'API", () => {
  const list = [
    app(3000, "/srv/copies/menu", "menu", false),
    app(3001, "/srv/copies/accueil", "accueil"),
    { ...app(3002, "/srv/autre", "main"), project_id: "p2" },
    app(5173, "/srv/copies/menu", "menu"),
    app(8080, "/srv/site", "travaux"),
  ];
  expect(appsOf(list, project).map(({ port }) => port)).toEqual([8080, 3001, 5173, 3000]);
});

test("sans branche, une copie porte le nom de son dossier", () => {
  expect(placeOf(app(3000, "/srv/copies/menu", null))).toBe("menu");
  expect(placeOf(app(3000, "/srv/copies/menu", "menu/hiver"))).toBe("menu/hiver");
});
