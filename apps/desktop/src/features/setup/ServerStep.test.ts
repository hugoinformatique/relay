import { describe, expect, it } from "vitest";
import { parseAddress } from "./ServerStep";

describe("adresse collée", () => {
  it.each([
    ["203.0.113.7", { host: "203.0.113.7" }],
    [" root@vps.example.com ", { host: "vps.example.com", user: "root" }],
    ["ssh debian@203.0.113.7", { host: "203.0.113.7", user: "debian" }],
    ["ssh -p 2222 debian@203.0.113.7", { host: "203.0.113.7", user: "debian", port: "2222" }],
    ["ssh debian@203.0.113.7 -p2222", { host: "203.0.113.7", user: "debian", port: "2222" }],
    ["debian@vps.example.com:2200", { host: "vps.example.com", user: "debian", port: "2200" }],
    ["[2001:db8::1]:2200", { host: "2001:db8::1", port: "2200" }],
    ["2001:db8::1", { host: "2001:db8::1" }],
    ["mon-p1.example.com", { host: "mon-p1.example.com" }],
    ["deux mots", { host: "deux mots" }],
    ["", { host: "" }],
  ])("%s", (input, expected) => {
    const parsed = parseAddress(input);
    expect(parsed).toEqual({ ...parsed, ...expected });
    expect([parsed.user, parsed.port]).toEqual([
      "user" in expected ? expected.user : undefined,
      "port" in expected ? expected.port : undefined,
    ]);
  });
});
