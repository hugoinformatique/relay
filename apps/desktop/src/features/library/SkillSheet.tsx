import { useState } from "react";
import { toolName } from "@/features/config/shared";
import { useTools } from "@/features/tools/ToolList";
import type { Schemas } from "@/lib/api";
import { api, useAction, useApi, useLink } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, Dialog, Disclosure, FailureNotice, Notice, Spinner, Technical } from "@/ui";
import css from "./library.module.css";
import { bankPath, GithubLink, refresh } from "./parts";

const text = t.library;

type ToolId = Schemas["ToolId"];

/** Skill à montrer. Le résumé en français n'existe que pour les skills conseillées. */
export interface Target {
  source: string;
  path: string;
  name: string;
  summary?: string;
}

/** Tout ce qu'une skill installera, avant de l'installer. */
export function SkillSheet({
  server,
  target,
  installed,
  onClose,
  onDone,
}: {
  server: string;
  target: Target;
  installed: Schemas["InstalledSkill"] | undefined;
  onClose: () => void;
  onDone: (name: string) => void;
}) {
  const { source, path } = target;
  const bank = useApi<Schemas["BankContent"]>(server, "library", bankPath(source));
  const commit = bank.data?.commit;
  const place = new URLSearchParams({ source, commit: commit ?? "", path });
  const preview = useApi<Schemas["SkillPreview"]>(
    server,
    "library",
    commit ? `/v1/library/skill?${place}` : null,
  );
  const offline = useLink(server).state === "offline";
  const available = useTools(server)
    .data?.filter((tool) => tool.installed)
    .map((tool) => tool.id);
  const [picked, setPicked] = useState<ToolId[]>();
  const tools = picked ?? installed?.tools ?? available ?? [];
  const install = useAction(async (skill: Schemas["SkillPreview"]) => {
    await api(server, "POST", "/v1/library/install", {
      source,
      commit: skill.commit,
      path,
      tools,
      // L'écran a prévenu que les changements faits à la main seraient perdus.
      replace: installed?.modified ?? false,
    } satisfies Schemas["InstallSkill"]).finally(() => refresh(server));
    onDone(skill.name);
  });

  const skill = preview.data;
  const failure = bank.error ?? preview.error;
  const current = skill !== undefined && installed?.tree === skill.tree && !installed.modified;
  const settled =
    current &&
    tools.length === installed.tools.length &&
    tools.every((tool) => installed.tools.includes(tool));
  const action = !installed
    ? text.install
    : installed.modified
      ? text.replace
      : current
        ? text.apply
        : text.update;
  return (
    <Dialog
      open
      title={target.name}
      onClose={onClose}
      footer={
        <>
          {settled && <p className={css.settled}>{text.upToDate}</p>}
          <Button onClick={onClose}>{settled ? t.common.close : t.common.cancel}</Button>
          {!settled && (
            <Button
              variant="primary"
              busy={install.isPending}
              disabled={!skill || tools.length === 0 || offline}
              onClick={() => skill && install.mutate(skill)}
            >
              {action}
            </Button>
          )}
        </>
      }
    >
      <p>{target.summary ?? skill?.description ?? ""}</p>
      {failure && !offline && (
        <FailureNotice
          failure={failure}
          action={
            <Button
              busy={bank.isFetching || preview.isFetching}
              onClick={() => void (bank.error ? bank.refetch() : preview.refetch())}
            >
              {t.common.retry}
            </Button>
          }
        />
      )}
      {!skill && !failure && (
        <p className={css.quiet} role="status">
          {offline ? (
            text.offline
          ) : (
            <>
              <Spinner /> {text.reading(source)}
            </>
          )}
        </p>
      )}
      {skill && (
        <>
          <p className={css.origin}>
            <span>{source}</span>
            <span>{skill.license ? text.license(skill.license) : text.noLicense}</span>
            <GithubLink path={`${source}/tree/${skill.commit}/${path}`} />
          </p>
          {installed?.modified && (
            <Notice tone="warn" title={text.edited}>
              {text.editedBody}
            </Notice>
          )}
          {skill.warnings.length > 0 && (
            <Notice tone="warn" title={text.check}>
              <ul className={css.warnings}>
                {skill.warnings.map((warning) => (
                  <li key={warning}>{text.warnings[warning]}</li>
                ))}
              </ul>
            </Notice>
          )}
          <div>
            <Disclosure label={text.read}>
              {target.summary && skill.description && <p>{skill.description}</p>}
              <Technical>{skill.content}</Technical>
              {skill.truncated && <p className={css.quiet}>{text.cut}</p>}
            </Disclosure>
            <Disclosure label={text.files(skill.files.length)}>
              <ul className={css.files}>
                {skill.files.map((file) => (
                  <li key={file.path}>
                    <span>{file.path}</span>
                    {file.program && <span>{text.program}</span>}
                  </li>
                ))}
              </ul>
            </Disclosure>
          </div>
          {(available?.length ?? 0) > 1 && (
            <fieldset className={css.choice}>
              <legend>{text.tools}</legend>
              {available?.map((tool) => (
                <label key={tool}>
                  <input
                    type="checkbox"
                    checked={tools.includes(tool)}
                    onChange={(event) =>
                      setPicked(
                        event.target.checked
                          ? [...tools, tool]
                          : tools.filter((other) => other !== tool),
                      )
                    }
                  />
                  {toolName(tool)}
                </label>
              ))}
            </fieldset>
          )}
          <p className={css.quiet}>{text.trust}</p>
        </>
      )}
      {install.error && <FailureNotice failure={install.error} />}
    </Dialog>
  );
}
