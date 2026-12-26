import { describe, expect, it } from "vitest";
import type { ChatItem } from "@/lib/api";
import { anchors, type Point } from "./points";

const NOW = 1_800_000_000_000;
const point = (id: string, text: string | null, at = NOW, kind: Point["kind"] = "request") => ({
  id,
  kind,
  at_ms: at,
  text,
});
const asked = (id: string, text: string, at = NOW + 500): ChatItem => ({
  id,
  order: 0,
  at_ms: at,
  content: { type: "user", text, images: 0 },
});
const found = (points: Point[], items: ChatItem[]) => [...anchors(points, items)];

describe("point d'une demande", () => {
  it("relie par le texte et l'heure, sans les repères d'images ni les blancs", () => {
    expect(
      found([point("p", "corrige  le menu")], [asked("a", "[Image #1] corrige le\nmenu")]),
    ).toEqual([["a", "p"]]);
  });

  it("accepte le début d'un texte que l'agent a coupé, pas d'un texte entier", () => {
    const long = "é".repeat(100);
    expect(found([point("p", long)], [asked("a", `${long} et la suite`)])).toEqual([["a", "p"]]);
    expect(found([point("p", "continue")], [asked("a", "continue sans moi")])).toEqual([]);
  });

  it("ne propose rien quand l'heure ou le texte ne suffisent pas à trancher", () => {
    const late = asked("a", "continue", NOW + 600_000);
    expect(found([point("p", "continue")], [late])).toEqual([]);
    // Deux points possibles pour une demande, puis deux demandes pour un point.
    const twice = [point("p", "continue"), point("q", "continue", NOW + 100)];
    expect(found(twice, [asked("a", "continue")])).toEqual([]);
    expect(
      found([point("p", "continue")], [asked("a", "continue"), asked("b", "continue", NOW + 900)]),
    ).toEqual([]);
  });

  it("ignore un point sans texte et celui pris avant un retour", () => {
    expect(found([point("p", null)], [asked("a", "continue")])).toEqual([]);
    expect(found([point("p", "continue", NOW, "restore")], [asked("a", "continue")])).toEqual([]);
  });
});
