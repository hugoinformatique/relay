import { useQuery } from "@tanstack/react-query";
import type { Schemas, Session } from "@/lib/api";
import { api, client, useLink } from "@/lib/server";
import type { Failure } from "@/lib/transport";

export type Issue = Schemas["Issue"];
export type Issues = Schemas["Issues"];
export type IssueDetail = Schemas["IssueDetail"];

const LIST = "/v1/issues";
const MINUTE = 60_000;

/** Tickets ouverts de tous les projets. Le sujet `pulls` les relit avec l'accès à GitHub. */
export function useIssues(server: string) {
  const online = useLink(server).state === "online";
  const query = useQuery<Issues, Failure>({
    queryKey: [server, "pulls", LIST],
    queryFn: () => api<Issues>(server, "GET", LIST),
    enabled: online,
    refetchOnMount: "always",
    // Tant que GitHub n'est pas prêt, on guette l'installation ou la connexion.
    refetchInterval: ({ state }) => (state.data?.access === "ready" ? 5 * MINUTE : 5000),
  });
  const refresh = async () => {
    const data = await api<Issues>(server, "GET", `${LIST}?fresh=true`);
    client.setQueryData([server, "pulls", LIST], data);
  };
  return { ...query, refresh };
}

export function useIssue(server: string, project: string, number: number) {
  const online = useLink(server).state === "online";
  const path = `/v1/projects/${project}/issues/${number}`;
  return useQuery<IssueDetail, Failure>({
    queryKey: [server, "pulls", path],
    queryFn: () => api<IssueDetail>(server, "GET", path),
    enabled: online,
    // Une session a pu le prendre depuis la dernière visite, d'ici ou d'un autre appareil.
    refetchOnMount: "always",
    refetchInterval: MINUTE,
  });
}

export const start = (
  server: string,
  project: string,
  number: number,
  wanted: Schemas["StartIssue"],
) => api<Session>(server, "POST", `/v1/projects/${project}/issues/${number}/start`, wanted);

/** Un ticket et le projet du serveur où le retrouver. */
export interface Ticket {
  issue: Issue;
  project: string;
  repository: string;
}

export function group(issues: Issues) {
  const groups: { mine: Ticket[]; others: Ticket[] } = { mine: [], others: [] };
  for (const repository of issues.repositories) {
    const [project] = repository.projects;
    if (!project) continue;
    for (const issue of repository.issues) {
      (issue.mine ? groups.mine : groups.others).push({
        issue,
        project,
        repository: repository.name,
      });
    }
  }
  const latest = (a: Ticket, b: Ticket) =>
    (b.issue.updated_at_ms ?? 0) - (a.issue.updated_at_ms ?? 0);
  groups.mine.sort(latest);
  groups.others.sort(latest);
  return groups;
}
