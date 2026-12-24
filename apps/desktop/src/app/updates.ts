import { useMutation, useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import type { AgentVersion, Schemas } from "@/lib/api";
import { client, useAppState, useLink } from "@/lib/server";
import { call, transport, type AppUpdate, type Failure } from "@/lib/transport";

const HALF_HOUR = 1_800_000;

/**
 * Nouvelle version de l'app : cherchée au démarrage, toutes les demi-heures, et au retour dans la
 * fenêtre si le Mac dormait. Installée d'un clic, ou d'elle-même si l'utilisateur l'a choisi.
 */
export function useAppUpdate() {
  const auto = useAppState().data?.auto_update ?? false;
  const [progress, setProgress] = useState<number | null>(null);
  const install = useMutation<void, Failure, { relaunch: boolean }>({
    mutationFn: async ({ relaunch }) => {
      setProgress(null);
      await (await transport()).installUpdate(setProgress, relaunch);
    },
  });
  // Déjà en place : l'app ouverte reste l'ancienne, et la chercher de nouveau la retrouverait.
  const installed = install.isSuccess;
  const check = useQuery<AppUpdate | null, Failure>({
    queryKey: ["app-update"],
    queryFn: async () => (await transport()).checkUpdate(),
    enabled: !installed,
    refetchInterval: HALF_HOUR,
    refetchIntervalInBackground: true,
    refetchOnWindowFocus: true,
    staleTime: HALF_HOUR,
    retry: false,
  });

  // Un essai par vérification : un échec attend la suivante au lieu de recommencer sans fin.
  const tried = useRef(0);
  const { mutate, isPending } = install;
  const { data: found, dataUpdatedAt } = check;
  useEffect(() => {
    if (!auto || !found || installed || isPending || tried.current === dataUpdatedAt) return;
    tried.current = dataUpdatedAt;
    mutate({ relaunch: false });
  }, [auto, found, installed, isPending, dataUpdatedAt, mutate]);

  const relaunch = useMutation<void, Failure>({
    mutationFn: async () => (await transport()).relaunch(),
  });
  return { auto, check, install, installed, progress, relaunch };
}

/** Compare l'agent du serveur à celui livré avec l'app. */
export function useAgentUpdate(server: string) {
  const online = useLink(server).state === "online";
  const version = useQuery<AgentVersion, Failure>({
    queryKey: [server, "update", "version"],
    queryFn: () => call<AgentVersion>("agent_version", { server }),
    enabled: online,
  });
  const update = useMutation<Schemas["UpdateStatus"], Failure>({
    mutationKey: [server, "agent-update"],
    mutationFn: () => call<Schemas["UpdateStatus"]>("agent_update", { server }),
    onSettled: () => client.invalidateQueries({ queryKey: [server] }),
  });
  return { version, update };
}
