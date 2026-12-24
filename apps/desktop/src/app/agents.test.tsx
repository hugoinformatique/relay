import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import type { Schemas } from "@/lib/api";
import { Agents, pick } from "./Agents";

afterEach(cleanup);

const agent = (id: number, state: Schemas["ToolState"]): Schemas["SessionAgent"] => ({
  id: String(id),
  title: `Tâche ${id}`,
  state,
  started_at_ms: Date.now() - 65_000,
  ended_at_ms: state === "running" ? null : Date.now() - 5_000,
});

it("garde les sous-agents au travail quand la place manque, dans l'ordre", () => {
  const agents = [1, 2, 3, 4, 5, 6, 7, 8].map((id) => agent(id, id === 2 ? "running" : "done"));
  expect(pick(agents).map(({ id }) => id)).toEqual(["2", "5", "6", "7", "8"]);
  expect(pick(agents.slice(0, 6))).toHaveLength(6);
});

it("montre chaque sous-agent, son état, et ouvre sa conversation", async () => {
  const open = vi.fn();
  render(<Agents agents={[agent(1, "done"), agent(2, "running")]} reading="1" onOpen={open} />);
  const rows = screen.getAllByRole("button");
  expect(rows).toHaveLength(2);
  expect(rows[0]?.getAttribute("aria-current")).toBe("true");
  expect(rows[1]?.textContent).toMatch(/Tâche 2, en cours.*1 min/);
  await userEvent.click(rows[1]!);
  expect(open).toHaveBeenCalledWith("2");
});

it("dit combien il en reste au-delà de six", async () => {
  const open = vi.fn();
  const agents = [1, 2, 3, 4, 5, 6, 7, 8].map((id) => agent(id, "running"));
  render(<Agents agents={agents} reading={undefined} onOpen={open} />);
  await userEvent.click(screen.getByRole("button", { name: "3 autres" }));
  expect(open).toHaveBeenCalledWith(undefined);
});
