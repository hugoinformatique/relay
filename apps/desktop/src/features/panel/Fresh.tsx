import { useQueries } from "@tanstack/react-query";
import { useState, type FormEvent } from "react";
import { useChoices } from "@/app/NewSession";
import { prepare } from "@/features/chat/Composer";
import type { Project, Server, Session } from "@/lib/api";
import { api, client, useAction, useLink, useLinks } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, FailureNotice, Notice, Select } from "@/ui";
import css from "./panel.module.css";

const text = t.panel.new;
const TOOL = "relay:panel:tool";

/** Projet, outil, texte, envoyer. */
export function Fresh({
  servers,
  value,
  onChange,
  onOpen,
}: {
  servers: Server[];
  value: string;
  onChange: (value: string) => void;
  onOpen: (server: Server, session: Session, unsent: boolean) => void;
}) {
  const links = useLinks();
  const projects = useQueries({
    queries: servers.map(({ id }) => ({
      queryKey: [id, "projects", "/v1/projects"],
      queryFn: () => api<Project[]>(id, "GET", "/v1/projects"),
      enabled: links[id]?.state === "online",
    })),
    combine: (lists) => lists.map((list) => list.data ?? []),
  });
  // Serveur, puis dossier du projet : vide pour le dossier personnel.
  const [where, setWhere] = useState(`${servers[0]?.id}\n`);
  const [serverId = "", cwd = ""] = where.split("\n");
  const server = servers.find(({ id }) => id === serverId) ?? servers[0];
  const choices = useChoices(server?.id ?? "").filter(
    ({ kind, ready }) => ready && (kind === "claude" || kind === "codex"),
  );
  const [picked, setPicked] = useState(() => localStorage.getItem(TOOL));
  const chosen = choices.find(({ key }) => key === picked) ?? choices[0];
  const offline = useLink(server?.id ?? "").state !== "online";

  const start = useAction(async () => {
    if (!server || !chosen) return;
    const session = await api<Session>(server.id, "POST", "/v1/sessions", {
      kind: chosen.kind,
      assistant: null,
      cwd: cwd || null,
      copy: null,
      team: false,
      account_id: chosen.account ?? null,
    });
    localStorage.setItem(TOOL, chosen.key);
    client.setQueryData<Session[]>([server.id, "sessions", "/v1/sessions"], (known = []) => [
      ...known.filter((other) => other.id !== session.id),
      session,
    ]);
    // À la suite : elle part quand l'outil est prêt, même s'il demande d'abord une autorisation.
    let unsent = false;
    try {
      await api(server.id, "POST", `/v1/sessions/${session.id}/queue`, { text: value.trim() });
    } catch {
      // La session existe : le texte l'y attend plutôt que d'en ouvrir une seconde.
      prepare(session.id, value.trim());
      unsent = true;
    }
    onOpen(server, session, unsent);
  });
  const nothing = !value.trim() || !chosen || offline;
  const send = (event?: FormEvent) => {
    event?.preventDefault();
    if (!nothing && !start.isPending) start.mutate(undefined);
  };

  return (
    <form className={css.fresh} data-new onSubmit={send}>
      <Select label={text.project} value={where} onChange={setWhere}>
        {servers.map((one, index) => {
          const options = [
            <option key="home" value={`${one.id}\n`}>
              {text.noProject}
            </option>,
            ...(projects[index] ?? []).map((project) => (
              <option key={project.id} value={`${one.id}\n${project.path}`}>
                {project.name}
              </option>
            )),
          ];
          return servers.length > 1 ? (
            <optgroup key={one.id} label={one.name}>
              {options}
            </optgroup>
          ) : (
            options
          );
        })}
      </Select>
      {choices.length > 0 && (
        <Select label={text.tool} value={chosen?.key ?? ""} onChange={setPicked}>
          {choices.map((choice) => (
            <option key={choice.key} value={choice.key}>
              {choice.name}
            </option>
          ))}
        </Select>
      )}
      <textarea
        autoFocus
        aria-label={text.text}
        placeholder={text.placeholder}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        onKeyDown={(event) => {
          if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing) return;
          event.preventDefault();
          send();
        }}
      />
      {offline ? (
        <Notice tone="warn" title={t.panel.offline} />
      ) : (
        choices.length === 0 && <p role="status">{text.noTool}</p>
      )}
      {start.error && <FailureNotice failure={start.error} />}
      <Button variant="primary" type="submit" busy={start.isPending} disabled={nothing}>
        {text.send}
      </Button>
    </form>
  );
}
