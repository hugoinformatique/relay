import { QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { client, handle, useApi } from "./server";
import { setTransport, type Transport } from "./transport";

afterEach(() => {
  cleanup();
  client.clear();
});

function State() {
  return <p>{useApi<string>("s", "mcp", "/v1/config/mcp/health").data ?? "rien"}</p>;
}

test("un changement annoncé pendant la première lecture n'est pas perdu", async () => {
  const replies: ((text: string) => void)[] = [];
  setTransport({
    call: () => new Promise((resolve) => replies.push(resolve)),
  } as unknown as Transport);
  act(() => handle({ type: "link", server: "s", status: { state: "online", via: "tunnel" } }));
  render(
    <QueryClientProvider client={client}>
      <State />
    </QueryClientProvider>,
  );
  await expect.poll(() => replies.length).toBe(1);

  act(() => handle({ type: "agent", server: "s", event: { type: "changed", topic: "mcp" } }));
  expect(replies).toHaveLength(1);
  act(() => replies[0]?.("en cours"));
  await expect.poll(() => replies.length).toBe(2);
  act(() => replies[1]?.("terminé"));
  expect(await screen.findByText("terminé")).toBeTruthy();
  expect(replies).toHaveLength(2);
});
