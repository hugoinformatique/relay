import { describe, expect, it } from "vitest";
import type { Project, Session } from "@/lib/api";
import { closeTab, families, homeOf, projectOf, show, stepTab, type Layout } from "./layout";

const layout = (tabs: string[], id?: string): Layout => ({
  tabs,
  view: id ? { kind: "session", id } : { kind: "home" },
  sidebar: true,
  inspector: true,
  mode: "chat" as const,
  modes: {},
});

describe("onglets", () => {
  it("n'ouvre jamais deux fois la même session", () => {
    const once = show(layout([]), { kind: "session", id: "a" });
    expect(show(once, { kind: "session", id: "a" }).tabs).toEqual(["a"]);
  });

  it("montre le voisin de l'onglet fermé", () => {
    expect(closeTab(layout(["a", "b", "c"], "b"), "b").view).toEqual({ kind: "session", id: "c" });
    expect(closeTab(layout(["a", "b"], "b"), "b").view).toEqual({ kind: "session", id: "a" });
    expect(closeTab(layout(["a"], "a"), "a").view).toEqual({ kind: "home" });
    expect(closeTab(layout(["a", "b"], "a"), "b").view).toEqual({ kind: "session", id: "a" });
  });

  it("passe d'un onglet à l'autre en boucle", () => {
    expect(stepTab(layout(["a", "b"], "b"), 1).view).toEqual({ kind: "session", id: "a" });
    expect(stepTab(layout(["a", "b"], "a"), -1).view).toEqual({ kind: "session", id: "b" });
    expect(stepTab(layout(["a", "b"]), 1).view).toEqual({ kind: "session", id: "a" });
  });
});

describe("projet d'une session", () => {
  const project = (path: string): Project => ({ id: path, name: path, path, git: null });

  it("choisit le dossier le plus profond et ignore les noms voisins", () => {
    const projects = [project("/h/p"), project("/h/p/sous"), project("/h/p-autre")];
    expect(projectOf("/h/p/sous/src", projects)?.path).toBe("/h/p/sous");
    expect(projectOf("/h/p-autre", projects)?.path).toBe("/h/p-autre");
    expect(projectOf("/h", projects)).toBeUndefined();
  });

  it("range une copie avec le projet d'où elle vient", () => {
    const projects = [project("/h/p"), project("/h/p/sous")];
    const copy = "/h/worktrees/p-tarifs";
    expect(homeOf({ cwd: copy, project_path: "/h/p/sous" }, projects)?.path).toBe("/h/p/sous");
    expect(homeOf({ cwd: copy, project_path: null }, projects)).toBeUndefined();
    // Projet retiré de la liste : le dossier de travail décide.
    expect(homeOf({ cwd: "/h/p", project_path: "/ailleurs" }, projects)?.path).toBe("/h/p");
  });
});

describe("équipe d'une session", () => {
  const session = (id: string, lead: string | null = null) => ({ id, lead }) as Session;
  const read = (sessions: Session[]) =>
    families(sessions).map(({ session: { id }, team }) => [id, team.map((member) => member.id)]);

  it("range chaque agent sous celle qui le dirige", () => {
    expect(
      read([session("a", "tete"), session("tete"), session("seule"), session("b", "tete")]),
    ).toEqual([
      ["tete", ["a", "b"]],
      ["seule", []],
    ]);
  });

  it("montre seul un agent dont la tête est fermée", () => {
    expect(read([session("a", "partie")])).toEqual([["a", []]]);
  });
});
