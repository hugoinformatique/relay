import { CaretUpDown, Check, HardDrives, Plus } from "@phosphor-icons/react";
import { useQueries } from "@tanstack/react-query";
import { useEffect } from "react";
import { CALM, useGreetPhones } from "@/features/settings/phones";
import type { Server, Session } from "@/lib/api";
import { api, useLink, useLinks } from "@/lib/server";
import { t } from "@/lib/text";
import { call, type LinkStatus } from "@/lib/transport";
import { Menu, MenuItem, MenuSeparator } from "@/ui";
import css from "./shell.module.css";
import { Thread } from "./Thread";

const text = t.shell;

export function linkText(status: LinkStatus): string {
  if (status.state === "online") return text.link[status.via];
  if (status.state === "connecting") return text.link.connecting;
  return status.retrying ? text.link.retrying : text.link.stopped;
}

/** Garde la liaison avec un serveur, affiché ou non : ses sessions peuvent avoir besoin de vous. */
export function Linked({ server }: { server: string }) {
  useGreetPhones(server, CALM);
  useEffect(() => {
    // Un échec arrive aussi par l'état de la liaison, que l'interface affiche.
    void call("connect", { server }).catch(() => undefined);
  }, [server]);
  return null;
}

/** Sessions qui attendent une réponse, par serveur. Rien pour un serveur dont on ne sait rien. */
function useWaiting(servers: Server[]): Record<string, number | undefined> {
  const links = useLinks();
  return useQueries({
    queries: servers.map(({ id }) => ({
      queryKey: [id, "sessions", "/v1/sessions"],
      queryFn: () => api<Session[]>(id, "GET", "/v1/sessions"),
      enabled: links[id]?.state === "online",
      refetchInterval: 8000,
    })),
    combine: (lists) =>
      Object.fromEntries(
        servers.map(({ id }, index) => [
          id,
          lists[index]?.data?.filter((session) => session.waiting).length,
        ]),
      ),
  });
}

/** Le serveur affiché, en tête de la barre latérale. Son menu mène aux autres. */
export function ServerSwitch({
  server,
  servers,
  onServer,
  onAdd,
}: {
  server: Server;
  servers: Server[];
  onServer: (id: string) => void;
  onAdd: () => void;
}) {
  const status = useLink(server.id);
  const links = useLinks();
  const others = servers.filter(({ id, step }) => id !== server.id && step === "done");
  const waiting = useWaiting(others);
  const elsewhere = others.reduce((sum, { id }) => sum + (waiting[id] ?? 0), 0);
  const note = ({ id, step }: Server) => {
    if (step !== "done") return text.servers.unfinished;
    if (waiting[id]) return text.servers.waiting(waiting[id]);
    return links[id]?.state === "offline" ? text.link.stopped : undefined;
  };
  return (
    <Menu
      trigger={
        <button type="button" className={css.server}>
          <Thread status={status} />
          <span>
            <strong>{server.name}</strong>
            <small>{status.state === "offline" ? text.link.stopped : linkText(status)}</small>
          </span>
          {elsewhere > 0 ? (
            <span className={css.elsewhere} title={text.servers.elsewhere(elsewhere)}>
              <span aria-hidden="true">{elsewhere}</span>
              <span className="visually-hidden">{text.servers.elsewhere(elsewhere)}</span>
            </span>
          ) : (
            <CaretUpDown size={14} aria-hidden="true" />
          )}
        </button>
      }
    >
      {servers.map((one) => (
        <MenuItem
          key={one.id}
          icon={one.id === server.id ? <Check size={16} /> : <HardDrives size={16} />}
          current={one.id === server.id}
          note={note(one)}
          onSelect={() => one.id !== server.id && onServer(one.id)}
        >
          {one.name}
        </MenuItem>
      ))}
      <MenuSeparator />
      <MenuItem icon={<Plus size={16} />} onSelect={onAdd}>
        {text.servers.add}
      </MenuItem>
    </Menu>
  );
}
