import { describe, expect, test } from "vitest";
import { advise, limitOf, rank, readingOf, type Candidate } from "./advice";

const NOW = Date.UTC(2026, 0, 10, 12);
const MIN = 60_000;
const DAY = 1440 * MIN;

/** `[utilisé, minutes avant l'échéance]` ; `"renewed"` : renouvelée ; absente : inconnue. */
type Spec = [number, number | null] | "renewed";

function account(id: string, five?: Spec, seven?: Spec, extra: Partial<Candidate> = {}): Candidate {
  const windows = [
    [300, five],
    [10_080, seven],
  ] as const;
  return {
    id,
    default: false,
    login: "logged_in",
    usage: {
      rate_limits: {
        source: "transcript",
        observed_at_ms: NOW,
        limits: windows.flatMap(([window_minutes, spec]) =>
          Array.isArray(spec)
            ? [
                {
                  window_minutes,
                  used_percent: spec[0],
                  resets_at_ms: spec[1] === null ? null : NOW + spec[1] * MIN,
                },
              ]
            : [],
        ),
      },
      renewed_minutes: windows.flatMap(([minutes, spec]) => (spec === "renewed" ? [minutes] : [])),
    },
    ...extra,
  };
}

const best = (...accounts: Candidate[]) => advise(accounts, NOW);

describe("les fenêtres", () => {
  test("renouvelée : rien d'utilisé, sans heure ; absente : inconnue", () => {
    const reading = readingOf(account("a", "renewed").usage, NOW);
    expect(reading[300]).toEqual({ used: 0, resetsAt: null, renewed: true });
    expect(reading[10_080]).toBeUndefined();
    expect(readingOf(account("a", [70, -1]).usage, NOW)[300]?.renewed).toBe(true);
  });

  test("la limite revient avec la plus tardive des fenêtres pleines", () => {
    const limit = (five: Spec, seven: Spec, refused = false) =>
      limitOf(readingOf(account("a", five, seven).usage, NOW), refused);
    expect(limit([100, 60], [101, 600])).toEqual({ until: NOW + 600 * MIN });
    expect(limit([100, null], [20, 600])).toEqual({ until: null });
    expect(limit([99, 60], [20, 600])).toBeUndefined();
    expect(limit([50, 60], [20, 600], true)).toEqual({ until: null });
    expect(limit("renewed", [20, 600], true)).toBeUndefined();
  });
});

describe("le compte conseillé", () => {
  test("presque inutilisé et renouvelé dans 20 minutes, il passe devant un compte neuf", () => {
    const fresh = account("fresh", [0, 300], [0, 10_000], { default: true });
    expect(best(fresh, account("soon", [12, 20], [30, 5000]))).toMatchObject({
      accountId: "soon",
      reason: { kind: "expiring", window: 300, resetsAt: NOW + 20 * MIN, rest: 88 },
    });
  });

  test("une échéance ne presse que dans son dernier cinquième, avec 30 % de reste", () => {
    const fresh = account("fresh", [0, 300]);
    expect(best(fresh, account("far", [12, 61]))?.accountId).toBe("fresh");
    expect(best(fresh, account("spent", [71, 5]))?.accountId).toBe("fresh");
  });

  test("la semaine pèse double", () => {
    const five = account("five", [20, 20]);
    const week = account("week", [0, 300], [40, DAY / MIN / 2]);
    expect(best(five, week)).toMatchObject({ accountId: "week", reason: { window: 10_080 } });
  });

  test("sinon le plus petit reste le plus grand, et à moins d'un point le compte par défaut", () => {
    const a = account("a", [10, 200], [60, 9000]);
    const b = account("b", [30, 200], [30, 9000]);
    expect(best(a, b)).toMatchObject({ accountId: "b", reason: { kind: "room", rest: 70 } });
    const c = account("c", [30.5, 200], undefined, { default: true });
    expect(best(b, c)?.accountId).toBe("c");
    expect(best(b, account("d", [30, 200]))?.accountId).toBe("b");
  });

  test("écarte les déconnectés et les pleins, et le dit", () => {
    const out = account("out", [0, 200], undefined, { login: "logged_out" });
    const full = account("full", [100, 200]);
    const ok = account("ok", [50, 200]);
    expect(best(out, full, ok)).toMatchObject({ accountId: "ok", only: true });
    expect(rank([out, full, ok], NOW).map((a) => a.accountId)).toEqual(["ok", "full"]);
  });

  test("aucun confortable : le moins bas", () => {
    expect(best(account("a", [90, 200]), account("b", [20, 200], [95, 9000]))).toMatchObject({
      accountId: "a",
      reason: { kind: "least", rest: 10 },
    });
  });

  test("sinon un compte connecté sans donnée", () => {
    expect(best(account("a", [100, 200]), account("b"))).toMatchObject({
      accountId: "b",
      reason: { kind: "unknown" },
    });
  });

  test("tout est bloqué : celui qui se libère le premier", () => {
    const a = account("a", [100, 30], [100, 5000]);
    const b = account("b", [100, 200], [10, 9000]);
    expect(best(a, b)).toMatchObject({
      accountId: "b",
      reason: { kind: "blocked", resetsAt: NOW + 200 * MIN },
    });
  });

  test("un compte qui vient de refuser n'est pas conseillé", () => {
    const refused = account("a", [10, 200], undefined, { refused: true });
    expect(best(refused, account("b", [80, 200]))?.accountId).toBe("b");
  });

  test("rien sans choix à faire ni donnée", () => {
    expect(best(account("a", [10, 200]))).toBeUndefined();
    expect(
      best(account("a", [10, 200]), account("b", [0, 9], undefined, { login: "logged_out" })),
    ).toBeUndefined();
    expect(best(account("a"), account("b"))).toBeUndefined();
  });
});
