import { useQuery } from "@tanstack/react-query";
import { useAssistants } from "@/features/tools/Assistants";
import { useTools } from "@/features/tools/ToolList";
import type { Service, ServiceIncident, Session } from "@/lib/api";
import { client } from "@/lib/server";
import { t } from "@/lib/text";
import { call, type Failure } from "@/lib/transport";

const text = t.services;
const CALM = 5 * 60_000;
const TROUBLED = 60_000;

/** Outils installés, plus GitHub : c'est lui qui porte les projets et leurs pull requests. */
export function useFollowed(server: string): string[] | undefined {
  const tools = useTools(server).data;
  const assistants = useAssistants(server).data;
  if (!tools) return undefined;
  const here = (list: { id: string; installed: boolean }[] = []) =>
    list.filter(({ installed }) => installed).map(({ id }) => id);
  return [...here(tools), ...here(assistants), "github"];
}

/**
 * État des fournisseurs de ces outils. Lu par le Mac, sur leurs pages publiques : il reste connu quand le
 * serveur ne répond plus.
 */
export function useServices(server: string) {
  const ids = useFollowed(server);
  const key = ["services", ...(ids ?? [])];
  const query = useQuery<Service[], Failure>({
    queryKey: key,
    queryFn: () => call<Service[]>("services", { ids }),
    enabled: ids !== undefined,
    // Plus souvent pendant un incident, et en revenant dans l'app.
    refetchInterval: ({ state }) => (state.data?.some(troubled) ? TROUBLED : CALM),
    refetchOnWindowFocus: true,
    staleTime: TROUBLED,
  });
  const refresh = async () => {
    const fresh = await call<Service[]>("services", { ids, fresh: true });
    client.setQueryData(key, fresh);
  };
  return { ...query, refresh };
}

/** Incidents qui touchent l'outil, ou dont le fournisseur ne dit pas ce qu'ils touchent. */
export const near = (service: Service): ServiceIncident[] =>
  service.incidents.filter(({ direct }) => direct !== false);

const announced = ({ level }: Service) =>
  level !== null && level !== "operational" && level !== "maintenance";

/** Panne annoncée sur ce dont l'outil dépend. Une maintenance ou un incident déjà corrigé n'en est pas une. */
export const failing = (service: Service): boolean =>
  announced(service) ||
  service.incidents.some(
    ({ direct, phase }) => direct && phase !== "maintenance" && phase !== "monitoring",
  );

/** À montrer en premier : une panne, une maintenance en cours ou un incident à la portée incertaine. */
export const troubled = (service: Service): boolean =>
  failing(service) || service.level === "maintenance" || near(service).length > 0;

/** Outil qui tourne dans une session. Un terminal simple ne dépend de personne. */
export const toolOf = (session: Session): string | undefined =>
  session.kind === "shell" ? undefined : (session.assistant ?? session.kind);

/** Phrase qui résume l'état d'un service, incidents compris. */
export function stateOf(service: Service): string {
  if (
    service.level === "operational" &&
    near(service).some(({ phase }) => phase === "monitoring")
  ) {
    return text.recovering;
  }
  return text.levels[service.level ?? "unknown"];
}
