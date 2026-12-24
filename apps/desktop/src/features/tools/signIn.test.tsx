import { expect, test } from "vitest";
import type { Account } from "@/lib/api";
import { daysLeft } from "./signIn";

const NOW = Date.UTC(2026, 0, 10, 12);
const DAY = 86_400_000;

const account = (end: number | null, login: Account["login"] = "logged_in"): Account => ({
  id: "claude",
  tool: "claude",
  label: "Claude Code",
  config_dir: "/home/demo/.claude",
  default: true,
  login,
  login_expires_at_ms: end,
});

test("une connexion ne s'annonce que dans ses trois derniers jours", () => {
  const left = (end: number) => daysLeft(account(end), NOW);
  expect(left(NOW + 30 * DAY)).toBeUndefined();
  expect(left(NOW + 3 * DAY + 1)).toBeUndefined();
  expect(left(NOW + 3 * DAY)).toBe(3);
  // Moins d'un jour : « expire aujourd'hui ».
  expect(left(NOW + DAY - 1)).toBe(0);
  expect(left(NOW)).toBeUndefined();
  expect(left(NOW - DAY)).toBeUndefined();
});

test("rien à annoncer sans échéance, ni pour un compte déjà déconnecté", () => {
  expect(daysLeft(account(null), NOW)).toBeUndefined();
  expect(daysLeft(account(NOW + DAY, "logged_out"), NOW)).toBeUndefined();
  expect(daysLeft(account(NOW + DAY, "unknown"), NOW)).toBeUndefined();
});
