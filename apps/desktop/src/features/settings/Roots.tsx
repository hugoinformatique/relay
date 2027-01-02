import { FolderSimple, X } from "@phosphor-icons/react";
import { useState } from "react";
import { useHome, useRoots } from "@/app/data";
import type { Schemas } from "@/lib/api";
import { tilde } from "@/lib/format";
import { api, client, useAction } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, FailureNotice, Field, IconButton } from "@/ui";
import css from "./settings.module.css";

const text = t.shell.settings;

function useSaveRoots(server: string) {
  return useAction(async (roots: string[]) => {
    const saved = await api<Schemas["Roots"]>(server, "PUT", "/v1/roots", { roots });
    client.setQueryData([server, "projects", "/v1/roots"], saved);
    await client.invalidateQueries({ queryKey: [server, "projects"] });
  });
}

/** Ajoute un dossier du serveur où chercher les projets. */
export function RootForm({
  server,
  roots,
  suggestion = "",
}: {
  server: string;
  roots: string[];
  suggestion?: string;
}) {
  const [path, setPath] = useState(suggestion);
  const [checked, setChecked] = useState(false);
  const save = useSaveRoots(server);
  const missing = checked && !path.trim();
  return (
    <form
      className={css.inline}
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        setChecked(true);
        if (!path.trim() || save.isPending) return;
        save.mutate([...roots, path.trim()], {
          onSuccess: () => {
            setPath("");
            setChecked(false);
          },
        });
      }}
    >
      <Field
        label={text.rootPath}
        latin
        placeholder={text.rootExample}
        value={path}
        error={missing ? text.rootMissing : save.error ? t.failure(save.error.code).fix : null}
        onChange={(event) => {
          setPath(event.target.value);
          if (save.error) save.reset();
        }}
      />
      <Button type="submit" busy={save.isPending}>
        {text.addRoot}
      </Button>
    </form>
  );
}

export function Roots({ server }: { server: string }) {
  const roots = useRoots(server);
  const home = useHome(server);
  const save = useSaveRoots(server);
  const list = roots.data?.roots ?? [];
  return (
    <>
      <p className={css.quiet}>{text.rootsBody}</p>
      <ul className={css.rows}>
        {list.map((path) => (
          <li key={path}>
            <FolderSimple size={16} aria-hidden="true" />
            <code className={css.main}>{tilde(path, home)}</code>
            <IconButton
              label={text.removeRoot(tilde(path, home))}
              onClick={() => save.mutate(list.filter((other) => other !== path))}
            >
              <X size={14} />
            </IconButton>
          </li>
        ))}
      </ul>
      {(roots.error ?? save.error) && <FailureNotice failure={(roots.error ?? save.error)!} />}
      <RootForm server={server} roots={list} />
    </>
  );
}
