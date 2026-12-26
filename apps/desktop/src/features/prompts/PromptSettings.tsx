import { CalendarPlus, PencilSimple, Trash } from "@phosphor-icons/react";
import { useState } from "react";
import { useCan, useProjects } from "@/app/data";
import { Section } from "@/app/Page";
import type { Preset } from "@/features/routines/plan";
import { api, useAction } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, Dialog, FailureNotice, IconButton, Spinner } from "@/ui";
import { PromptDialog } from "./PromptDialog";
import { reload, usePrompts, type SavedPrompt } from "./prompts";
import css from "./prompts.module.css";

const text = t.prompts;

/** La section des réglages où les demandes enregistrées se rangent. */
export function PromptSettings({
  server,
  onPlan,
}: {
  server: string;
  onPlan: (preset: Preset) => void;
}) {
  const prompts = usePrompts(server);
  const can = useCan(server);
  const projects = useProjects(server).data ?? [];
  const [edited, setEdited] = useState<{ prompt?: SavedPrompt }>();
  const [removed, setRemoved] = useState<SavedPrompt>();
  const remove = useAction(async (id: string) => {
    try {
      await api(server, "DELETE", `/v1/prompts/${id}`);
    } finally {
      await reload(server);
    }
  });
  const close = () => {
    setRemoved(undefined);
    remove.reset();
  };
  // Un agent plus ancien ne les garde pas : la section n'apparaît pas.
  if (!prompts.known) return null;
  const scope = (path: string | null | undefined) => {
    if (!path) return text.everywhere;
    const project = projects.find((item) => item.path === path);
    return project ? text.here(project.name) : text.elsewhere;
  };
  return (
    <Section title={text.title}>
      {!prompts.data && !prompts.error && <Spinner />}
      {prompts.error && <FailureNotice failure={prompts.error} />}
      {prompts.data?.length === 0 && <p className={css.quiet}>{text.emptyBody}</p>}
      {Boolean(prompts.data?.length) && (
        <ul className={css.saved}>
          {prompts.data?.map((prompt) => (
            <li key={prompt.id}>
              <div>
                <strong>{prompt.name}</strong>
                <small>{scope(prompt.project_path)}</small>
                <p>{prompt.text}</p>
              </div>
              {can("routines") && (
                <IconButton
                  label={text.program(prompt.name)}
                  onClick={() =>
                    onPlan({
                      name: prompt.name,
                      text: prompt.text,
                      ...(prompt.project_path && { cwd: prompt.project_path }),
                    })
                  }
                >
                  <CalendarPlus size={16} />
                </IconButton>
              )}
              <IconButton label={text.edit(prompt.name)} onClick={() => setEdited({ prompt })}>
                <PencilSimple size={15} />
              </IconButton>
              <IconButton label={text.remove(prompt.name)} onClick={() => setRemoved(prompt)}>
                <Trash size={15} />
              </IconButton>
            </li>
          ))}
        </ul>
      )}
      {prompts.data && (
        <div>
          <Button onClick={() => setEdited({})}>{text.add}</Button>
        </div>
      )}
      {edited && <PromptDialog server={server} {...edited} onClose={() => setEdited(undefined)} />}
      <Dialog
        open={removed !== undefined}
        onClose={close}
        title={text.removeTitle(removed?.name ?? "")}
        footer={
          <>
            <Button onClick={close} autoFocus>
              {t.common.cancel}
            </Button>
            <Button
              variant="danger"
              busy={remove.isPending}
              onClick={() => removed && remove.mutate(removed.id, { onSuccess: close })}
            >
              {text.removeConfirm}
            </Button>
          </>
        }
      >
        <p>{text.removeBody}</p>
        {remove.error && <FailureNotice failure={remove.error} />}
      </Dialog>
    </Section>
  );
}
