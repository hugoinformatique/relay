import { useMutation, useQuery } from "@tanstack/react-query";
import { useEffect } from "react";
import type { Measure, PublicPort, Security, Server } from "@/lib/api";
import { client, useApi, useLink } from "@/lib/server";
import { call, type Failure } from "@/lib/transport";

export const MEASURES = ["ssh", "firewall", "bans", "updates"] as const satisfies Measure[];

/** Ce que SSH accepte, constaté d'ici comme le ferait un inconnu. */
export interface Doors {
  password: boolean;
  key: boolean;
  /** Tailscale ouvre sans clé ni mot de passe : le SSH du serveur ne se voit pas. */
  open: boolean;
}

export type State = "on" | "off" | "unknown";

export function stateOf(measure: Measure, security: Security, doors: Doors | undefined): State {
  if (measure === "ssh") {
    if (doors && !doors.open) return doors.password ? "off" : "on";
    return security.ssh.active ? "on" : "unknown";
  }
  const { active } = security[measure];
  return active == null ? "unknown" : active ? "on" : "off";
}

/**
 * Ce qui se constate se propose. Un réglage dont l'état échappe à Relay reste tel quel. À travers Tailscale
 * en particulier, la nouvelle connexion qui sert de preuve ne passerait pas par le SSH du serveur : elle
 * ne prouverait rien sur la clé.
 */
export const canChoose = (state: State): boolean => state === "off";

export const portId = (port: Pick<PublicPort, "port" | "transport">): string =>
  `${port.port}/${port.transport}`;

const KEPT = new Set(["80/tcp", "443/tcp", "443/udp", "51820/udp"]);
/** Un site ou un VPN reste en service sans y penser. Le reste se choisit. */
export const keptByDefault = (port: PublicPort): boolean => KEPT.has(portId(port));

export function useProtection(server: Server, watching: boolean) {
  const online = useLink(server.id).state === "online";
  const security = useApi<Security>(server.id, "security", "/v1/security", {
    refetchInterval: watching ? 1000 : undefined,
  });
  const doors = useQuery<Doors, Failure>({
    queryKey: [server.id, "doors"],
    queryFn: () => call<Doors>("ssh_probe", server.target),
    enabled: online,
    // Une réponse d'hier ne dit rien d'aujourd'hui.
    gcTime: 0,
  });
  const run = security.data?.run ?? undefined;
  // La preuve attendue par le serveur : une connexion neuve, qui dépose le jeton. Un essai manqué
  // recommence, jusqu'à ce que le serveur revienne de lui-même en arrière.
  const { mutate } = useMutation<unknown, Failure, string>({
    mutationFn: (token) => call("security_confirm", { server: server.id, token }),
    retry: 50,
    retryDelay: 3000,
  });
  const token = watching && run?.phase === "confirm" ? run.token : undefined;
  useEffect(() => {
    if (token) mutate(token);
  }, [token, mutate]);
  // Relu avant que la fenêtre se ferme : ce qui se trouve derrière est déjà à jour.
  const phase = watching ? run?.phase : undefined;
  useEffect(() => {
    if (phase) void client.invalidateQueries({ queryKey: [server.id, "doors"] });
  }, [phase, server.id]);
  return { security, doors, run };
}
