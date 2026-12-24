import { QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test } from "vitest";
import { client, handle } from "@/lib/server";
import { setTransport, type Transport } from "@/lib/transport";
import { useTool } from "./useTool";

let posted: string[] = [];

/** `refusal` : l'agent voit une session que l'app ne connaît pas encore. */
function serve(sessions: object[], refusal = false) {
  posted = [];
  setTransport({
    call: (_: string, args: { method: string; path: string }) => {
      if (args.path === "/v1/sessions") return Promise.resolve(sessions);
      if (args.method !== "POST") return Promise.resolve({ id: "j1", state: "succeeded" });
      posted.push(args.path);
      return refusal && !args.path.includes("close_sessions")
        ? // eslint-disable-next-line @typescript-eslint/prefer-promise-reject-errors
          Promise.reject({ code: "sessions_open" })
        : Promise.resolve({ id: "j1" });
    },
  } as unknown as Transport);
}

function Tool() {
  const { update, question } = useTool("s", { kind: "claude" }, "Claude Code");
  return (
    <>
      <button type="button" onClick={update}>
        Lancer
      </button>
      {question}
    </>
  );
}

const show = async () => {
  render(
    <QueryClientProvider client={client}>
      <Tool />
    </QueryClientProvider>,
  );
  await waitFor(() => expect(client.isFetching()).toBe(0));
};

const session = (id: string, kind: string, state = "running") => ({
  id,
  kind,
  state,
  name: `Session ${id}`,
});
const confirm = () => screen.findByRole("button", { name: "Fermer la session et mettre à jour" });

beforeEach(() =>
  act(() => handle({ type: "link", server: "s", status: { state: "online", via: "tunnel" } })),
);
afterEach(() => {
  cleanup();
  client.clear();
});

test("une session ouverte : rien ne part sans accord, puis l'agent reçoit l'ordre de fermer", async () => {
  serve([session("1", "claude")], true);
  await show();
  await userEvent.click(screen.getByRole("button", { name: "Lancer" }));
  expect(await screen.findByText("La session « Session 1 » s’en sert.")).toBeTruthy();
  // Seule la demande refusée est partie, sans l'ordre de fermer.
  expect(posted).toEqual(["/v1/tools/claude/update"]);
  await userEvent.click(await confirm());
  expect(posted.at(-1)).toBe("/v1/tools/claude/update?close_sessions=true");
});

test("l'agent accepte : la mise à jour part sans question, même avec une session quittée", async () => {
  serve([session("1", "codex"), session("2", "claude")]);
  await show();
  await userEvent.click(screen.getByRole("button", { name: "Lancer" }));
  expect(posted).toEqual(["/v1/tools/claude/update"]);
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("un refus de l'agent ouvre la même question", async () => {
  serve([], true);
  await show();
  await userEvent.click(screen.getByRole("button", { name: "Lancer" }));
  expect(await screen.findByRole("dialog")).toBeTruthy();
  expect(posted).toEqual(["/v1/tools/claude/update"]);
});
