import { describe, expect, it } from "vitest";
import { ago, gigabytes, moment, tilde, when } from "./format";

const now = new Date(2026, 11, 22, 15, 30).getTime();
const at = (day: number, hour: number, minute = 0) =>
  new Date(2026, 11, day, hour, minute).getTime();

describe("dates", () => {
  it("dit l'ancienneté en mots courts", () => {
    expect(ago(now - 20_000, now)).toBe("à l’instant");
    expect(ago(at(22, 15, 18), now)).toBe("12 min");
    expect(ago(at(22, 9), now)).toBe("6 h");
    expect(ago(at(21, 23), now)).toBe("hier");
    expect(ago(at(18, 9), now)).toBe("18 déc.");
  });

  it("dit une échéance sans ambiguïté", () => {
    expect(when(at(22, 18, 40), now)).toBe("à 18:40");
    expect(when(at(23, 9), now)).toBe("demain à 09:00");
    expect(when(at(24, 9), now)).toBe("jeudi à 09:00");
    expect(when(at(30, 9), now)).toBe("30 déc. à 09:00");
  });

  it("commence une ligne par le jour, jamais par « à »", () => {
    expect(moment(at(22, 12, 49), now)).toBe("Aujourd’hui à 12:49");
    expect(moment(at(21, 9), now)).toBe("Hier à 09:00");
    expect(moment(at(18, 9), now)).toBe("18 déc. à 09:00");
  });
});

describe("valeurs", () => {
  it("n'annonce jamais plus de place qu'il n'en reste", () => {
    expect(gigabytes(1.99 * 1024 ** 3)).toBe("1,9 Go");
  });

  it("n'abrège que le vrai dossier personnel", () => {
    expect(tilde("/home/moi/projets", "/home/moi")).toBe("~/projets");
    expect(tilde("/home/moins/projets", "/home/moi")).toBe("/home/moins/projets");
    expect(tilde("/srv", undefined)).toBe("/srv");
  });
});
