import { QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { client } from "@/lib/server";
import { setTransport, type Transport } from "@/lib/transport";
import { PhoneDialog } from "./PhoneDialog";

const mac = { id: "d1", name: "Mac", created_at_ms: 0, last_seen_ms: null, current: true };
const phone = { ...mac, id: "d2", name: "iPhone", current: false };

const pairing = () => ({
  link: "relay://pair?v=1&host=100.64.0.9&port=7410&fp=ab&code=0A1B2C3D4E&name=vps",
  qr: { size: 21, path: "M0,0h7v1h-7z" },
  code: "0A1B2C3D4E",
  expires_at_ms: Date.now() + 300_000,
});

let asked = 0;
let greeted = 0;
// jsdom ne fait pas défiler : une erreur dans une fenêtre le demande.
Element.prototype.scrollIntoView = () => undefined;

function serve(answer: () => Promise<unknown>) {
  asked = 0;
  greeted = 0;
  setTransport({
    call: (name: string) => {
      if (name === "greet_phones") {
        greeted += 1;
        return Promise.resolve(0);
      }
      expect(name).toBe("pair_phone");
      asked += 1;
      return answer();
    },
  } as unknown as Transport);
}

function view(devices = [mac], attempt = 1) {
  return (
    <QueryClientProvider client={client}>
      <PhoneDialog
        server="s"
        devices={devices}
        open
        attempt={attempt}
        known={new Set(["d1"])}
        onRenew={() => undefined}
        onClose={() => undefined}
      />
    </QueryClientProvider>
  );
}

afterEach(() => {
  cleanup();
  client.clear();
  vi.useRealTimers();
});

const code = () => screen.queryByRole("img", { name: /QR code/ });

test("le code, son lien et le temps restant sont montrés", async () => {
  serve(() => Promise.resolve(pairing()));
  render(view());
  expect(await screen.findByRole("img", { name: /QR code/ })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Copier le lien" })).toBeTruthy();
  expect(screen.getByText(/expire dans (5 min 00|4 min 59)/)).toBeTruthy();
});

test("à l'expiration le code s'efface et un neuf est proposé", async () => {
  vi.useFakeTimers();
  serve(() => Promise.resolve(pairing()));
  render(view());
  await act(() => vi.advanceTimersByTimeAsync(50));
  expect(code()).toBeTruthy();
  await act(() => vi.advanceTimersByTimeAsync(301_000));
  expect(code()).toBeNull();
  expect(screen.queryByRole("button", { name: "Copier le lien" })).toBeNull();
  expect(screen.getByRole("button", { name: "Nouveau code" })).toBeTruthy();
  expect(asked).toBe(1);
});

test("un nouvel appareil remplace le code par une confirmation", async () => {
  serve(() => Promise.resolve(pairing()));
  const { rerender } = render(view());
  await screen.findByRole("img", { name: /QR code/ });
  rerender(view([mac, phone]));
  expect(screen.getByText("iPhone est relié à votre serveur")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Terminé" })).toBeTruthy();
  expect(code()).toBeNull();
});

test("sans Tailscale, l'écran explique quoi faire et ne montre aucun code", async () => {
  // eslint-disable-next-line @typescript-eslint/prefer-promise-reject-errors
  serve(() => Promise.reject({ code: "phone_needs_tailscale" }));
  render(view());
  expect(await screen.findByText(/Tailscale sur le serveur et sur l’iPhone/)).toBeTruthy();
  expect(code()).toBeNull();
});

test("tant que le code est montré, le serveur est proposé aux iPhone proches", async () => {
  vi.useFakeTimers();
  serve(() => Promise.resolve(pairing()));
  const screenful = render(view());
  await act(() => vi.advanceTimersByTimeAsync(50));
  expect(greeted).toBe(1);
  await act(() => vi.advanceTimersByTimeAsync(9_100));
  expect(greeted).toBe(4);
  screenful.rerender(view([mac, phone]));
  await act(() => vi.advanceTimersByTimeAsync(9_000));
  expect(greeted).toBe(4);
});
