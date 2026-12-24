import { useState } from "react";
import { Page } from "@/app/Page";
import type { Project, Schemas } from "@/lib/api";
import { useApi, useLink } from "@/lib/server";
import { t } from "@/lib/text";
import { FailureNotice, Segments, Select, Spinner } from "@/ui";
import css from "./config.module.css";
import { HealthLine, OtherServers, useMcpHealth } from "./health";
import { Instructions } from "./Instructions";
import { McpList } from "./McpList";
import { context, Problems } from "./shared";

const text = t.config;
type Part = "mcp" | "instructions";

// Aucun événement ne signale un fichier modifié sur le serveur : on relit de temps en temps.
const REREAD = { refetchInterval: 30_000 };

export function ConfigView({ server }: { server: string }) {
  const [part, setPart] = useState<Part>("mcp");
  const [project, setProject] = useState("");
  const query = project ? `?project=${encodeURIComponent(project)}` : "";
  const projects = useApi<Project[]>(server, "projects", "/v1/projects");
  const accounts = useApi<Schemas["Accounts"]>(server, "accounts", "/v1/accounts");
  const mcp = useApi<Schemas["McpServers"]>(server, "config", `/v1/config/mcp${query}`, REREAD);
  const files = useApi<Schemas["Instructions"]>(
    server,
    "config",
    `/v1/config/instructions${query}`,
    REREAD,
  );
  const health = useMcpHealth(server);
  const offline = useLink(server).state === "offline";
  const ctx = context(accounts.data?.accounts);

  const current = { mcp, instructions: files }[part];
  const counted = (label: string, count: number | undefined) =>
    count === undefined ? label : `${label} ${count}`;

  return (
    <Page
      title={text.title}
      actions={
        <Select hiddenLabel label={text.project} value={project} onChange={setProject}>
          <option value="">{text.everything}</option>
          {projects.data?.map((entry) => (
            <option key={entry.id} value={entry.id}>
              {entry.name}
            </option>
          ))}
        </Select>
      }
    >
      <div className={css.body}>
        <div className={css.head}>
          <Segments
            label={text.parts}
            value={part}
            onChange={setPart}
            options={[
              { value: "mcp", label: counted(text.mcp, mcp.data?.servers.length) },
              {
                value: "instructions",
                label: counted(text.instructions, files.data?.files.length),
              },
            ]}
          />
          <p className={css.quiet}>
            {part === "mcp" && `${text.aboutMcp} `}
            {text.readOnly}
          </p>
        </div>
        {offline && (
          // Le bandeau de la fenêtre annonce la coupure : ici, seulement ce qu'elle change.
          <p className={css.quiet} role="status">
            {current.data ? text.offlineStale : text.offlineEmpty}
          </p>
        )}
        {current.error && !offline && <FailureNotice failure={current.error} />}
        {!current.data && !current.error && !offline && (
          <p className={css.loading} role="status">
            <Spinner /> {text.loading}
          </p>
        )}
        {part === "mcp" && mcp.data && (
          <>
            <Problems problems={mcp.data.problems} short={ctx.short} />
            <HealthLine health={health} />
            <McpList servers={mcp.data.servers} ctx={ctx} health={health} />
            {!project && <OtherServers known={mcp.data.servers} ctx={ctx} health={health} />}
          </>
        )}
        {part === "instructions" && files.data && (
          <Instructions key={query} server={server} files={files.data.files} ctx={ctx} />
        )}
      </div>
    </Page>
  );
}
