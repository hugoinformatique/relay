import { useQuery } from "@tanstack/react-query";
import { call, type Failure } from "@/lib/transport";

/** Pendant « Ajouter un iPhone ». */
export const LOOKING = 3_000;
/** Le reste du temps. L'agent ne rend personne quand un second appareil est déjà relié. */
export const CALM = 30_000;

/**
 * Propose le serveur aux iPhone qui cherchent le leur, quand le réseau Tailscale interdit à l'agent de
 * les appeler lui-même. Un échec ne se montre pas : le QR code reste là.
 */
export function useGreetPhones(server: string, pace: number, enabled = true) {
  useQuery<number, Failure>({
    queryKey: ["greet_phones", server, pace],
    queryFn: () => call<number>("greet_phones", { server }),
    enabled,
    refetchInterval: pace,
    refetchIntervalInBackground: true,
    retry: false,
    gcTime: 0,
  });
}
