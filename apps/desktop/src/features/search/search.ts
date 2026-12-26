import { useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import type { Schemas } from "@/lib/api";
import { api, useLink } from "@/lib/server";
import type { Failure } from "@/lib/transport";

export type Found = Schemas["FoundConversation"];

/** En dessous, presque tout correspond. */
export const SHORTEST = 3;
/** Le temps de finir un mot avant de faire lire tous les journaux. */
const PAUSE = 250;

/**
 * Cherche ce qui est tapé, après une courte pause. Chaque recherche a sa clé : une réponse arrivée
 * trop tard n'est jamais montrée pour d'autres mots.
 */
export function useSearch(server: string, typed: string, enabled: boolean) {
  const wanted = typed.trim();
  const [asked, setAsked] = useState("");
  useEffect(() => {
    const timer = setTimeout(() => setAsked(wanted), PAUSE);
    return () => clearTimeout(timer);
  }, [wanted]);
  const online = useLink(server).state === "online";
  const active = enabled && online && [...wanted].length >= SHORTEST;
  const current = active && asked === wanted;
  const query = useQuery<Schemas["SearchResults"], Failure>({
    queryKey: [server, "search", asked],
    queryFn: () =>
      api<Schemas["SearchResults"]>(server, "GET", `/v1/search?q=${encodeURIComponent(asked)}`),
    enabled: current,
    gcTime: 0,
    retry: false,
  });
  return {
    active,
    data: current ? query.data : undefined,
    error: current ? query.error : null,
    pending: active && !(current && (query.data !== undefined || query.error !== null)),
  };
}
