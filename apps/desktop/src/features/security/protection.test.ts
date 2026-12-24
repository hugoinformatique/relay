import { expect, test } from "vitest";
import type { Guard, PublicPort, Security } from "@/lib/api";
import { canChoose, keptByDefault, stateOf } from "./protection";

const guard = (active: boolean | null, by: string | null = null): Guard => ({ active, by });
const security = (more: Partial<Security> = {}): Security => ({
  ssh: guard(null),
  firewall: guard(false),
  bans: guard(false),
  updates: guard(false),
  ports: [],
  docker: false,
  reboot_required: false,
  obstacle: null,
  script: "",
  run: null,
  ...more,
});
const doors = (password: boolean, open = false) => ({ password, open, key: true });

test("ce que SSH accepte se juge sur une vraie tentative", () => {
  const set = security({ ssh: guard(true, "Relay") });
  expect(stateOf("ssh", security(), doors(true))).toBe("off");
  expect(stateOf("ssh", security(), doors(false))).toBe("on");
  // Le réglage est posé, mais SSH accepte toujours un mot de passe : il ne protège pas.
  expect(stateOf("ssh", set, doors(true))).toBe("off");
  // Derrière Tailscale, la tentative n'apprend rien.
  expect(stateOf("ssh", security(), doors(false, true))).toBe("unknown");
  expect(canChoose(stateOf("ssh", security(), doors(false, true)))).toBe(false);
  expect(stateOf("ssh", set, doors(false, true))).toBe("on");
  expect(stateOf("ssh", security(), undefined)).toBe("unknown");
});

test("un pare-feu dont les règles ne se lisent pas n'est pas proposé", () => {
  const unread = security({ firewall: guard(null, "nftables") });
  const state = stateOf("firewall", unread, doors(true));
  expect(state).toBe("unknown");
  expect(canChoose(state)).toBe(false);
  expect(canChoose(stateOf("firewall", security(), undefined))).toBe(true);
  expect(canChoose("on")).toBe(false);
});

test("un site et un VPN restent ouverts, une base de données se choisit", () => {
  const port = (port: number, transport: PublicPort["transport"] = "tcp"): PublicPort => ({
    port,
    transport,
    service: null,
    program: null,
    ssh: false,
  });
  expect([port(80), port(443), port(443, "udp"), port(51820, "udp")].every(keptByDefault)).toBe(
    true,
  );
  expect([port(5432), port(80, "udp"), port(3000)].some(keptByDefault)).toBe(false);
});
