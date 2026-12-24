import { QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { drafted } from "@/features/chat/Composer";
import { useQuotas } from "@/features/usage/quotas";
import type { Account, Schemas, Session } from "@/lib/api";
import { client, handle } from "@/lib/server";
import { setTransport, type Transport } from "@/lib/transport";
import { AccountLine } from "./AccountLine";
import { Banner } from "./Banner";
import { NewSessionDialog, useLaunch } from "./NewSession";
import { SwitchAccount } from "./SwitchAccount";
import type { useAgentUpdate } from "./updates";

// jsdom ne défile pas.
Element.prototype.scrollIntoView = () => undefined;

const HOUR = 3_600_000;

const account = (id: string, label: string, main = false): Account => ({
  id,
  tool: "claude",
  label,
  config_dir: `/home/demo/${id}`,
  default: main,
  login: "logged_in",
});
const accounts = [account("pro", "Pro", true), account("perso", "Perso")];

const usage = (
  id: string,
  used: number | undefined,
  renewed: number[] = [],
): Schemas["AccountUsage"] => ({
  account_id: id,
  tool: "claude",
  daily: [],
  renewed_minutes: renewed,
  rate_limits:
    used === undefined
      ? null
      : {
          source: "transcript",
          observed_at_ms: Date.now(),
          limits: [
            { window_minutes: 300, used_percent: used, resets_at_ms: Date.now() + 4 * HOUR },
          ],
        },
});

const session: Session = {
  id: "one",
  name: "claude",
  kind: "claude",
  cwd: "/home/demo",
  cols: 80,
  rows: 24,
  created_at_ms: 0,
  state: "running",
  viewers: 0,
  account_id: "pro",
};

const sent = vi.fn();
let served: Schemas["AccountUsage"][] = [];
let refusal: string | undefined;

function serve(entries: Schemas["AccountUsage"][]) {
  served = entries;
  setTransport({
    call: (_: string, args: { method: string; path: string; body?: object }) => {
      if (args.method === "POST") {
        sent(args.path, args.body);
        return refusal
          ? Promise.reject(Object.assign(new Error(), { code: refusal }))
          : Promise.resolve({ ...session, account_id: "perso" });
      }
      const replies: Record<string, unknown> = {
        "/v1/accounts": { accounts, detected: [] },
        "/v1/usage?days=30": { days: 30, indexing: false, accounts: served, sessions: [] },
        "/v1/sessions": [session],
        "/v1/tools": [{ id: "claude", installed: true }],
        "/v1/assistants": [],
      };
      return Promise.resolve(replies[args.path] ?? null);
    },
  } as unknown as Transport);
}

const show = (children: React.ReactNode) =>
  render(<QueryClientProvider client={client}>{children}</QueryClientProvider>);

beforeEach(() => {
  refusal = undefined;
  act(() => handle({ type: "link", server: "s", status: { state: "online", via: "tunnel" } }));
});
afterEach(() => {
  cleanup();
  client.clear();
  sent.mockReset();
});

const change = vi.fn();
const see = vi.fn();
function Line({ of = session }: { of?: Session }) {
  const quotas = useQuotas("s");
  return <AccountLine session={of} quotas={quotas} onSwitch={change} onUsage={see} />;
}

test("la ligne montre le compte et ses barres, et ouvre le changement", async () => {
  serve([usage("pro", 85)]);
  show(<Line />);
  const meter = await screen.findByRole("meter", {
    name: /^Principal, 85 % des 5 heures utilisés/,
  });
  expect(meter.getAttribute("aria-valuenow")).toBe("85");
  expect(screen.getByText("85 %")).toBeTruthy();
  await userEvent.click(
    screen.getByRole("button", { name: "Compte Principal, changer de compte" }),
  );
  await userEvent.click(meter);
  expect(change).toHaveBeenCalledTimes(2);
});

test("avec un seul compte, la ligne n'a que les barres et mène à la consommation", async () => {
  serve([usage("pro", 10)]);
  accounts.pop();
  show(<Line />);
  await userEvent.click(await screen.findByRole("button", { name: "Voir la consommation" }));
  expect(screen.queryByText("Principal")).toBeNull();
  expect(see).toHaveBeenCalled();
  accounts.push(account("perso", "Perso"));
});

test("limites inconnues : aucune valeur, jamais un faux zéro", async () => {
  serve([usage("pro", undefined)]);
  show(<Line />);
  const meters = await screen.findAllByRole("meter", { name: /limites pas encore connues/ });
  expect(meters).toHaveLength(2);
  expect(meters.some((meter) => meter.hasAttribute("aria-valuenow"))).toBe(false);
});

test("fenêtre renouvelée : barre vide qui le dit", async () => {
  serve([usage("pro", undefined, [300])]);
  show(<Line of={{ ...session, limited: true }} />);
  const meter = await screen.findByRole("meter", {
    name: "Principal, Fenêtre de 5 heures renouvelée",
  });
  expect(meter.getAttribute("aria-valuenow")).toBe("0");
});

test("limite atteinte : l'heure du retour, ou rien si elle est inconnue", async () => {
  serve([usage("pro", 100)]);
  show(<Line />);
  expect(await screen.findByText(/^Limite, retour (demain )?à \d\d:\d\d$/)).toBeTruthy();
  expect(screen.queryByRole("meter")).toBeNull();
  cleanup();
  client.clear();
  serve([usage("pro", 20)]);
  show(<Line of={{ ...session, limited: true }} />);
  expect(await screen.findByText("Limite atteinte")).toBeTruthy();
});

function Opening() {
  const launch = useLaunch("s", () => undefined);
  return (
    <NewSessionDialog
      server="s"
      projects={[]}
      project={undefined}
      mode="chat"
      launch={launch}
      onInstall={() => undefined}
      onClose={() => undefined}
    />
  );
}

test("le compte conseillé est présélectionné, sans défaire un choix fait à la main", async () => {
  serve([usage("pro", 60), usage("perso", 20)]);
  show(<Opening />);
  const perso = await screen.findByRole("radio", { name: "Claude Code, Perso, conseillé" });
  expect(perso.getAttribute("aria-checked")).toBe("true");
  expect(screen.getByText("Conseillé : le plus de marge, 80 % restants")).toBeTruthy();

  await userEvent.click(screen.getByRole("radio", { name: "Claude Code, Principal" }));
  served = [usage("pro", 90), usage("perso", 1)];
  await act(() => client.invalidateQueries({ queryKey: ["s", "usage"] }));
  expect(
    screen.getByRole("radio", { name: "Claude Code, Principal" }).getAttribute("aria-checked"),
  ).toBe("true");
});

const agent = {
  version: { data: undefined },
  update: { isPending: false },
} as unknown as ReturnType<typeof useAgentUpdate>;

test("le bandeau propose l'autre compte quand la session affichée est à sa limite", async () => {
  serve([usage("pro", 100), usage("perso", 20)]);
  const choose = vi.fn();
  show(
    <Banner server="s" agent={agent} session={session} onSwitch={choose} onServices={vi.fn()} />,
  );
  await userEvent.click(await screen.findByRole("button", { name: "Continuer avec Perso" }));
  expect(screen.getByText(/^Principal a atteint sa limite/)).toBeTruthy();
  expect(choose).toHaveBeenCalledWith(session, "perso");
  expect(sent).not.toHaveBeenCalled();
});

test("pas de bandeau quand aucun autre compte n'est utilisable", async () => {
  serve([usage("pro", 100), usage("perso", 100)]);
  show(
    <Banner server="s" agent={agent} session={session} onSwitch={vi.fn()} onServices={vi.fn()} />,
  );
  await act(() => new Promise((done) => setTimeout(done, 20)));
  expect(screen.queryByRole("status")).toBeNull();
});

test("confirmer envoie le compte choisi et prépare la suite sans l'envoyer", async () => {
  serve([usage("pro", 100), usage("perso", 20)]);
  const switched = vi.fn();
  const close = vi.fn();
  show(<SwitchAccount server="s" session={session} onSwitched={switched} onClose={close} />);
  await screen.findByRole("meter", { name: /^Perso, 20 %/ });
  await userEvent.click(screen.getByRole("button", { name: "Continuer avec Perso" }));
  expect(sent.mock.calls).toEqual([["/v1/sessions/one/account", { account_id: "perso" }]]);
  expect(switched).toHaveBeenCalled();
  expect(close).toHaveBeenCalled();
  expect(drafted("one")).toBe(true);
});

test("un refus s'explique et la fenêtre reste ; une session au travail ne bascule pas", async () => {
  serve([usage("pro", 20), usage("perso", 20)]);
  refusal = "conversation_diverged";
  const close = vi.fn();
  show(<SwitchAccount server="s" session={session} onSwitched={vi.fn()} onClose={close} />);
  await userEvent.click(await screen.findByRole("button", { name: "Continuer avec Perso" }));
  expect(
    await screen.findByText("La conversation a continué séparément sous l’autre compte"),
  ).toBeTruthy();
  expect(close).not.toHaveBeenCalled();

  cleanup();
  sent.mockReset();
  show(
    <SwitchAccount
      server="s"
      session={{ ...session, working: true }}
      onSwitched={vi.fn()}
      onClose={close}
    />,
  );
  await userEvent.click(await screen.findByRole("button", { name: "Continuer avec Perso" }));
  expect(screen.getByText("La session travaille encore")).toBeTruthy();
  expect(sent).not.toHaveBeenCalled();
});
