import { useEffect, useState } from "react";
import { useHome, useRoots } from "@/app/data";
import { RootForm } from "@/features/settings/Roots";
import type { Schemas } from "@/lib/api";
import { tilde } from "@/lib/format";
import { api, client, useAction, useJob } from "@/lib/server";
import { t } from "@/lib/text";
import {
  Button,
  Dialog,
  FailureNotice,
  Field,
  Notice,
  Segments,
  Select,
  Spinner,
  Technical,
} from "@/ui";
import css from "@/app/shell.module.css";

const text = t.shell.addProject;

export function AddProject({
  server,
  onOpen,
  onClose,
}: {
  server: string;
  onOpen: (project: string) => void;
  onClose: () => void;
}) {
  const roots = useRoots(server);
  const home = useHome(server);
  const [mode, setMode] = useState<"clone" | "create">("clone");
  const [url, setUrl] = useState("");
  const [name, setName] = useState("");
  const [picked, setPicked] = useState<string>();
  const [checked, setChecked] = useState(false);
  const root = picked ?? roots.data?.roots[0];
  const create = useAction((body: Schemas["CreateProject"]) =>
    api<Schemas["CreatedProject"]>(server, "POST", "/v1/projects", body),
  );
  const made = create.data;
  const job = useJob(server, made?.job?.id) ?? made?.job;
  const failed = job?.state === "failed";
  const busy = create.isPending || (made !== undefined && !failed);
  const ready = made !== undefined && (!made.job || job?.state === "succeeded");

  useEffect(() => {
    if (!ready) return;
    void client.invalidateQueries({ queryKey: [server, "projects"] }).then(() => {
      onOpen(made.project_id);
      onClose();
    });
  }, [ready, made, server, onOpen, onClose]);

  const missing = mode === "clone" ? !url.trim() : !name.trim();
  return (
    <Dialog
      open
      onClose={onClose}
      title={text.title}
      footer={
        <>
          <Button onClick={onClose}>{busy ? t.common.close : t.common.cancel}</Button>
          <Button variant="primary" type="submit" form="add-project" busy={busy} disabled={!root}>
            {mode === "clone" ? text.submitClone : text.submitCreate}
          </Button>
        </>
      }
    >
      {roots.data?.roots.length === 0 && (
        <>
          <p>{text.noRoot}</p>
          <RootForm server={server} roots={[]} suggestion="~/projets" />
        </>
      )}
      {!roots.data && !roots.error && <Spinner />}
      {roots.error && <FailureNotice failure={roots.error} />}
      <form
        id="add-project"
        className={css.form}
        hidden={!root}
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          setChecked(true);
          if (missing || busy || !root) return;
          create.mutate({
            root,
            name: name.trim() || null,
            clone_url: mode === "clone" ? url.trim() : null,
          });
        }}
      >
        <Segments
          label={text.mode}
          value={mode}
          onChange={(next) => {
            setMode(next);
            setChecked(false);
            create.reset();
          }}
          options={[
            { value: "clone", label: text.clone },
            { value: "create", label: text.create },
          ]}
        />
        {mode === "clone" && (
          <Field
            label={text.url}
            latin
            placeholder={text.urlExample}
            value={url}
            hint={text.urlHint}
            error={checked && missing ? text.urlMissing : null}
            onChange={(event) => setUrl(event.target.value)}
          />
        )}
        <Field
          label={mode === "clone" ? text.nameOptional : text.name}
          value={name}
          error={mode === "create" && checked && missing ? text.nameMissing : null}
          onChange={(event) => setName(event.target.value)}
        />
        {(roots.data?.roots.length ?? 0) > 1 && root && (
          <Select label={text.root} value={root} onChange={setPicked}>
            {roots.data?.roots.map((path) => (
              <option key={path} value={path}>
                {tilde(path, home)}
              </option>
            ))}
          </Select>
        )}
      </form>
      {create.error && <FailureNotice failure={create.error} />}
      {failed && (
        <Notice tone="danger" title={text.failed}>
          <p>{text.failedFix}</p>
          <Technical>{job.output.trim()}</Technical>
        </Notice>
      )}
    </Dialog>
  );
}
