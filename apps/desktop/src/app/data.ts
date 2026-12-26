import type { Project, Schemas, Session } from "@/lib/api";
import { useApi } from "@/lib/server";

export const useSessions = (server: string) =>
  // L'agent signale les ouvertures et fermetures. L'activité, elle, se relit.
  useApi<Session[]>(server, "sessions", "/v1/sessions", { refetchInterval: 8000 });

export const useProjects = (server: string) =>
  useApi<Project[]>(server, "projects", "/v1/projects");

export const useRoots = (server: string) =>
  useApi<Schemas["Roots"]>(server, "projects", "/v1/roots");

export const useHealth = (server: string, refetchInterval?: number) =>
  useApi<Schemas["Health"]>(server, "health", "/v1/health", { refetchInterval });

/** Ce que sait faire l'agent installé : une version plus ancienne n'a pas toutes les fonctions. */
export function useCan(server: string) {
  const known = useHealth(server).data?.capabilities;
  return (capability: string) => known?.includes(capability) ?? false;
}

/** Dossier personnel sur le serveur, déduit des comptes : `~/.claude` y est toujours. */
export function useHome(server: string): string | undefined {
  const accounts = useApi<Schemas["Accounts"]>(server, "accounts", "/v1/accounts").data?.accounts;
  const directory = accounts?.find((account) => account.default)?.config_dir;
  return directory?.slice(0, directory.lastIndexOf("/"));
}
