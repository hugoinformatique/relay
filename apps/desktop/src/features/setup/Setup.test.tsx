import { QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import type { Offer } from "@/lib/api";
import { client } from "@/lib/server";
import { setTransport, type Transport } from "@/lib/transport";
import { Setup } from "./Setup";

const offer = (provider: string, more: Partial<Offer> = {}): Offer => ({
  provider,
  plan: "M",
  vcpus: 4,
  ram_gb: 8,
  disk_gb: 80,
  arm: false,
  monthly_cents: 1019,
  renewal_cents: null,
  commitment_months: 0,
  setup_cents: null,
  price_read_at_ms: Date.UTC(2026, 11, 23, 12),
  stock: "unknown",
  regions: [],
  url: `https://${provider.toLowerCase()}.example`,
  paid_link: false,
  ...more,
});

const asked = vi.fn();
const opened = vi.fn();

function show(offers: Offer[] = []) {
  setTransport({
    call: (name: string, args: unknown) => {
      asked(name, args);
      const replies: Record<string, unknown> = {
        state: {
          servers: [],
          version: "0",
          device: "Mac",
          appearance: "system",
          auto_update: false,
        },
        offers: { checked_at_ms: 0, offers },
      };
      return Promise.resolve(replies[name]);
    },
    openUrl: opened,
  } as unknown as Transport);
  render(
    <QueryClientProvider client={client}>
      <Setup server={undefined} onDone={() => undefined} />
    </QueryClientProvider>,
  );
}

afterEach(() => {
  cleanup();
  client.clear();
  vi.clearAllMocks();
});

test("une machine chez soi : la bonne commande, puis la bonne adresse", async () => {
  const user = userEvent.setup();
  show();
  await user.click(screen.getByRole("button", { name: /^Sur une machine à moi/ }));
  expect(screen.getByText("hostname -I")).toBeTruthy();
  expect(screen.getByText(/ne la joindra que depuis ce réseau/)).toBeTruthy();

  // Ailleurs, Tailscale devient nécessaire : ses commandes apparaissent.
  await user.click(screen.getByRole("radio", { name: "Ailleurs" }));
  expect(screen.getByText(/tailscale\.com\/install\.sh/)).toBeTruthy();
  expect(screen.getByRole("button", { name: "Télécharger Tailscale" })).toBeTruthy();
  await user.click(screen.getByRole("radio", { name: "Sur les deux machines" }));
  expect(screen.queryByText(/tailscale\.com\/install\.sh/)).toBeNull();
  await user.click(screen.getByRole("button", { name: "J’ai son adresse" }));
  expect(screen.getByText(/Elle commence par 100/)).toBeTruthy();

  await user.click(screen.getByRole("button", { name: "Revenir" }));
  expect(screen.getByText("Préparons votre machine")).toBeTruthy();
});

test("un Mac comme serveur : l'app dit qu'elle ne sait pas encore faire", async () => {
  const user = userEvent.setup();
  show();
  await user.click(screen.getByRole("button", { name: /^Sur une machine à moi/ }));
  await user.click(screen.getByRole("radio", { name: "macOS" }));
  expect(screen.getByText(/ne peut pas encore accueillir/)).toBeTruthy();
  expect(screen.queryByRole("button", { name: "J’ai son adresse" })).toBeNull();
});

test("je ne sais pas : quelques mots suffisent pour une taille et des offres", async () => {
  const user = userEvent.setup();
  show([
    offer("Alpha", { stock: "available", regions: ["Gravelines"] }),
    offer("Beta", { renewal_cents: 1799, commitment_months: 24 }),
    offer("Gamma", { monthly_cents: null, price_read_at_ms: null }),
    offer("Delta", { stock: "sold_out" }),
  ]);
  await user.click(screen.getByRole("button", { name: /^Je ne sais pas/ }));
  await user.type(screen.getByRole("textbox"), "Deux sites avec une base de données");
  expect(screen.getByRole("radio", { name: "Deux ou trois" }).ariaChecked).toBe("true");
  const database = screen.getByRole("checkbox", { name: /base de données/ });
  expect((database as HTMLInputElement).checked).toBe(true);
  // Ce que l'on corrige à la main l'emporte sur le texte.
  await user.click(database);
  await user.click(screen.getByRole("button", { name: "Voir le conseil" }));
  expect(screen.getByText("Prenez 8 Go de mémoire")).toBeTruthy();
  expect(asked).toHaveBeenCalledWith("offers", { ram_gb: 8 });

  expect(await screen.findByText("En stock : Gravelines")).toBeTruthy();
  expect(screen.getByText("Aucun de ces liens n’est rémunéré.", { exact: false })).toBeTruthy();
  const beta = within(screen.getByRole("button", { name: /^Beta/ }));
  expect(beta.getByText(/10,19.*puis 17,99.*par mois/)).toBeTruthy();
  expect(screen.getByText("Prix sur le site")).toBeTruthy();
  expect(screen.queryByText(/^Delta/)).toBeNull();
  await user.click(screen.getByRole("button", { name: "Voir 1 autre offre" }));
  expect(screen.getByText("Épuisé en Europe")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: /^Alpha/ }));
  expect(opened).toHaveBeenCalledWith("https://alpha.example");

  await user.click(screen.getByRole("radio", { name: "16 Go" }));
  expect(asked).toHaveBeenCalledWith("offers", { ram_gb: 16 });
  await user.click(screen.getByRole("button", { name: "J’ai mon serveur" }));
  expect(screen.getByText("Connectez votre serveur")).toBeTruthy();
});

test("un lien rémunéré est annoncé avant la liste et sur son offre", async () => {
  const user = userEvent.setup();
  show([offer("Alpha", { paid_link: true })]);
  await user.click(screen.getByRole("button", { name: /^Je ne sais pas/ }));
  await user.click(screen.getByRole("button", { name: "Voir le conseil" }));
  expect(await screen.findByText(/Certains liens nous rémunèrent/)).toBeTruthy();
  expect(screen.getByText("Lien rémunéré")).toBeTruthy();
});
