import { expect, test } from "vitest";
import { dayTitle, shift } from "@/features/today/day";
import { moment, nextRun, outcomeText, rhythmText } from "./rhythm";

const at = (year: number, month: number, day: number, hour = 0, minute = 0) =>
  new Date(year, month - 1, day, hour, minute).getTime();
/** Un samedi. */
const NOW = at(2026, 12, 26, 12);

test("le rythme se lit en toutes lettres", () => {
  const weekly = (...days: string[]) =>
    rhythmText({ type: "weekly", days: days as never, at: "09:00" }, NOW);
  expect(weekly("monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday")).toBe(
    "tous les jours à 09:00",
  );
  expect(weekly("thursday", "monday")).toBe("le lundi et le jeudi à 09:00");
  expect(weekly("monday", "tuesday", "wednesday", "thursday", "friday")).toBe(
    "du lundi au vendredi à 09:00",
  );
  expect(rhythmText({ type: "monthly", day: 1, at: "08:00" }, NOW)).toBe("le 1er du mois à 08:00");
  expect(rhythmText({ type: "once", at_ms: at(2027, 1, 3, 17, 10) }, NOW)).toBe(
    "une fois le 3 janvier 2027 à 17:10",
  );
});

test("le prochain passage annoncé est celui que le serveur retiendra", () => {
  // Samedi midi : l'heure du jour est passée, c'est le samedi suivant.
  expect(nextRun({ type: "weekly", days: ["saturday"], at: "09:00" }, NOW)).toBe(at(2027, 1, 2, 9));
  expect(nextRun({ type: "weekly", days: ["saturday"], at: "13:00" }, NOW)).toBe(
    at(2026, 12, 26, 13),
  );
  // Un mois plus court passe son dernier jour.
  const monthly = { type: "monthly", day: 31, at: "08:00" } as const;
  expect(nextRun(monthly, at(2027, 2, 1))).toBe(at(2027, 2, 28, 8));
  expect(nextRun(monthly, at(2027, 4, 1))).toBe(at(2027, 4, 30, 8));
  expect(nextRun({ type: "once", at_ms: NOW - 1 }, NOW)).toBeUndefined();
});

test("les jours voisins se nomment, les autres sont datés", () => {
  expect(moment(at(2026, 12, 27, 9), NOW)).toBe("demain à 09:00");
  expect(moment(at(2026, 12, 25, 23, 5), NOW)).toBe("hier à 23:05");
  expect(moment(at(2027, 1, 1, 9), NOW)).toBe("le vendredi 1er janvier 2027 à 09:00");
});

test("un passage manqué dit sa raison, même inconnue de cette app", () => {
  const run = { id: "a", at_ms: NOW, outcome: "failed" } as const;
  expect(outcomeText({ ...run, reason: "server_off" })).toBe("Échec : le serveur était éteint");
  expect(outcomeText({ ...run, reason: "no_commit" })).toBe(
    "Échec : Ce projet n’a encore aucun commit",
  );
  expect(outcomeText({ ...run, reason: "nouveau_code" })).toBe(
    "Échec : cause non précisée, code nouveau_code",
  );
});

test("le résumé se feuillette jour par jour, années comprises", () => {
  expect(shift("2027-01-01", -1)).toBe("2026-12-31");
  expect(shift("2027-03-28", 1)).toBe("2027-03-29");
  expect(dayTitle("2026-12-26", NOW)).toBe("Samedi 26 décembre");
  expect(dayTitle("2025-03-01", NOW)).toBe("Samedi 1er mars 2025");
});
