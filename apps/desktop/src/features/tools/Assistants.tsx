import { useState } from "react";
import type { Schemas } from "@/lib/api";
import { useApi } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, Disclosure, FailureNotice } from "@/ui";
import { Logo } from "./icons";
import { JobProgress } from "./JobProgress";
import css from "./tools.module.css";
import { useTool } from "./useTool";

type Assistant = Schemas["Assistant"];
const text = t.assistants;

export const useAssistants = (server: string) =>
  useApi<Assistant[]>(server, "tools", "/v1/assistants");

/** Outils des autres éditeurs : ceux qui sont là, puis tous ceux que l'on peut ajouter. */
export function Assistants({ server }: { server: string }) {
  // Un agent plus ancien ne connaît pas cette route : rien à proposer.
  const all = useAssistants(server).data;
  // Un outil installé à l'instant reste à sa place, avec la suite à donner.
  const [fresh, setFresh] = useState<string[]>([]);
  if (!all?.length) return null;
  const here = all.filter(({ id, installed }) => installed && !fresh.includes(id));
  const rest = all.filter((assistant) => !here.includes(assistant));
  const row = (assistant: Assistant) => (
    <Row
      key={assistant.id}
      server={server}
      assistant={assistant}
      onInstall={() => setFresh((known) => [...known, assistant.id])}
    />
  );
  return (
    <>
      {here.length > 0 && <ul className={css.list}>{here.map(row)}</ul>}
      {rest.length > 0 && (
        <Disclosure label={text.more(rest.length)}>
          <div className={css.others}>
            <p>{text.about}</p>
            {([false, true] as const).map((open) => {
              const group = rest.filter((assistant) => assistant.open === open);
              return (
                group.length > 0 && (
                  <section key={`${open}`}>
                    <h3>{open ? text.anyModel : text.ownModel}</h3>
                    <ul className={css.list}>{group.map(row)}</ul>
                  </section>
                )
              );
            })}
          </div>
        </Disclosure>
      )}
    </>
  );
}

function Row({
  server,
  assistant,
  onInstall,
}: {
  server: string;
  assistant: Assistant;
  onInstall: () => void;
}) {
  const { id, name, vendor, installed, version } = assistant;
  const access = text.access[id];
  const { job, running, error, install, update, question } = useTool(
    server,
    { kind: "assistant", assistant: id },
    name,
  );
  return (
    <li className={css.tool}>
      <div className={css.head}>
        <Logo id={id} size={20} />
        <div className={css.name}>
          <strong>{name}</strong>
          <small>
            {installed && !running
              ? job?.state === "succeeded"
                ? text.next
                : version
                  ? t.tools.version(version)
                  : t.tools.versionUnknown
              : `${vendor}${access ? `, ${access}` : ""}`}
          </small>
        </div>
        {!installed ? (
          <Button
            busy={running}
            aria-label={t.tools.install(name)}
            onClick={() => install(onInstall)}
          >
            {text.install}
          </Button>
        ) : (
          assistant.update_command &&
          job?.state !== "succeeded" && (
            <Button
              variant="plain"
              busy={running}
              aria-label={text.updateNamed(name)}
              onClick={update}
            >
              {t.tools.update}
            </Button>
          )
        )}
      </div>
      {error && <FailureNotice failure={error} />}
      {question}
      {job && job.state !== "succeeded" && <JobProgress job={job} name={name} />}
    </li>
  );
}
