import type { Schemas } from "@/lib/api";
import { api, client, useAction, useApi } from "@/lib/server";
import type { Failure } from "@/lib/transport";
import { FailureNotice } from "@/ui";
import css from "./settings.module.css";

export function Toggle({
  label,
  body,
  checked,
  error,
  onChange,
}: {
  label: string;
  body: string;
  checked: boolean;
  error: Failure | null;
  onChange: (checked: boolean) => void;
}) {
  return (
    <div className={css.toggle}>
      <label>
        <input
          type="checkbox"
          checked={checked}
          onChange={(event) => onChange(event.target.checked)}
        />
        {label}
      </label>
      <small>{body}</small>
      {error && <FailureNotice failure={error} />}
    </div>
  );
}

/** Réglage tenu par l'agent : il vaut aussi quand ce Mac est fermé. */
export function ServerToggle({
  server,
  topic,
  path,
  label,
  body,
}: {
  server: string;
  topic: Schemas["Topic"];
  path: string;
  label: string;
  body: string;
}) {
  const setting = useApi<{ enabled: boolean }>(server, topic, path);
  const save = useAction((enabled: boolean) => {
    // Le choix se voit tout de suite ; l'état relu fait foi, même après un échec.
    client.setQueryData([server, topic, path], { enabled });
    return api(server, "PUT", path, { enabled }).finally(() =>
      client.invalidateQueries({ queryKey: [server, topic, path] }),
    );
  });
  // Un agent plus ancien ne connaît pas ce réglage.
  if (!setting.data) return null;
  return (
    <Toggle
      label={label}
      body={body}
      checked={setting.data.enabled}
      error={save.error}
      onChange={(enabled) => save.mutate(enabled)}
    />
  );
}
