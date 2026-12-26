import { useState } from "react";
import { useProjects } from "@/app/data";
import type { Schemas } from "@/lib/api";
import { api, useAction, useLink } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, Dialog, FailureNotice, Field, Select } from "@/ui";
import { inside, reload, type SavedPrompt } from "./prompts";
import css from "./prompts.module.css";

const text = t.prompts;

/** Enregistre une demande nouvelle, ou change celle qu'on lui donne. */
export function PromptDialog({
  server,
  prompt,
  draft = "",
  folders = [],
  onClose,
}: {
  server: string;
  prompt?: SavedPrompt | undefined;
  /** Texte de départ d'une demande nouvelle. */
  draft?: string;
  /** Dossiers de la session : leur projet est proposé. */
  folders?: string[];
  onClose: () => void;
}) {
  const projects = useProjects(server).data ?? [];
  const offline = useLink(server).state !== "online";
  const [name, setName] = useState(prompt?.name ?? "");
  const [request, setRequest] = useState(prompt?.text ?? draft);
  const [picked, setScope] = useState(prompt ? (prompt.project_path ?? "") : undefined);
  const around = projects.find((item) => folders.some((folder) => inside(folder, item.path)));
  const scope = picked ?? around?.path ?? "";
  const [checked, setChecked] = useState(false);
  const save = useAction(async (settings: Schemas["PromptSettings"]) => {
    try {
      await (prompt
        ? api(server, "PUT", `/v1/prompts/${prompt.id}`, settings)
        : api(server, "POST", "/v1/prompts", settings));
    } finally {
      await reload(server);
    }
  });
  const failure =
    save.error?.code === "invalid_message"
      ? { ...save.error, code: "invalid_request_text" }
      : save.error;
  return (
    <Dialog
      open
      onClose={onClose}
      title={prompt ? text.editTitle : text.newTitle}
      footer={
        <>
          <Button onClick={onClose}>{t.common.cancel}</Button>
          <Button
            variant="primary"
            type="submit"
            form="prompt"
            busy={save.isPending}
            disabled={offline}
          >
            {text.submit}
          </Button>
        </>
      }
    >
      <form
        id="prompt"
        className={css.form}
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          setChecked(true);
          if (!name.trim() || !request.trim() || save.isPending || offline) return;
          save.mutate(
            { name: name.trim(), text: request, project_path: scope || null },
            { onSuccess: onClose },
          );
        }}
      >
        <Field
          label={text.name}
          value={name}
          maxLength={80}
          error={checked && !name.trim() ? text.nameMissing : null}
          onChange={(event) => setName(event.target.value)}
        />
        <label className={css.area}>
          <span>{text.text}</span>
          <textarea
            rows={4}
            value={request}
            aria-invalid={(checked && !request.trim()) || undefined}
            onChange={(event) => setRequest(event.target.value)}
          />
          {checked && !request.trim() && <small role="alert">{text.textMissing}</small>}
        </label>
        <Select label={text.scope} value={scope} onChange={setScope}>
          <option value="">{text.everywhere}</option>
          {projects.map((item) => (
            <option key={item.id} value={item.path}>
              {text.here(item.name)}
            </option>
          ))}
          {scope && !projects.some((item) => item.path === scope) && (
            <option value={scope}>{text.elsewhere}</option>
          )}
        </Select>
        {failure && <FailureNotice failure={failure} />}
      </form>
    </Dialog>
  );
}
