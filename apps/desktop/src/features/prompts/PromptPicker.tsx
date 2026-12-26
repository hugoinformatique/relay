import { useState, type KeyboardEvent } from "react";
import { t } from "@/lib/text";
import { Button, FailureNotice, Spinner } from "@/ui";
import { offered, usePrompts, type SavedPrompt } from "./prompts";
import css from "./prompts.module.css";

const text = t.prompts;

/** Au-dessus de la saisie : on tape pour filtrer, Entrée ajoute au brouillon, rien ne part. */
export function PromptPicker({
  server,
  folders,
  draft,
  onPick,
  onSave,
  onClose,
}: {
  server: string;
  /** Dossiers de la session : les demandes de leur projet passent devant. */
  folders: string[];
  draft: string;
  onPick: (prompt: SavedPrompt) => void;
  onSave: () => void;
  onClose: () => void;
}) {
  const prompts = usePrompts(server);
  const [typed, setTyped] = useState("");
  const [picked, setPicked] = useState(0);
  const found = offered(prompts.data ?? [], folders, typed);
  const chosen = found[Math.min(picked, found.length - 1)];
  const press = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.nativeEvent.isComposing) return;
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step && found.length > 0) {
      event.preventDefault();
      setPicked((Math.min(picked, found.length - 1) + step + found.length) % found.length);
    } else if (event.key === "Enter") {
      event.preventDefault();
      if (chosen) onPick(chosen);
    }
  };
  return (
    <div
      className={css.picker}
      role="group"
      aria-label={text.title}
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        event.preventDefault();
        event.stopPropagation();
        onClose();
      }}
    >
      <input
        autoFocus
        className={css.search}
        role="combobox"
        aria-label={text.search}
        aria-expanded="true"
        aria-controls="saved-prompts"
        aria-activedescendant={chosen && `prompt-${chosen.id}`}
        placeholder={text.search}
        value={typed}
        onChange={(event) => {
          setTyped(event.target.value);
          setPicked(0);
        }}
        onKeyDown={press}
      />
      <ul id="saved-prompts" role="listbox" aria-label={text.title}>
        {found.map((prompt) => (
          <li
            key={prompt.id}
            id={`prompt-${prompt.id}`}
            role="option"
            aria-selected={prompt === chosen}
            ref={(row) => {
              if (prompt === chosen) row?.scrollIntoView?.({ block: "nearest" });
            }}
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => onPick(prompt)}
          >
            <span>{prompt.name}</span>
            <small>{prompt.text}</small>
          </li>
        ))}
      </ul>
      {!prompts.data && !prompts.error && (
        <p role="status">
          <Spinner /> {text.loading}
        </p>
      )}
      {prompts.error && <FailureNotice failure={prompts.error} />}
      {prompts.data && found.length === 0 && (
        <p role="status">{prompts.data.length === 0 ? text.empty : text.none}</p>
      )}
      <div className={css.foot}>
        <Button variant="plain" disabled={!draft.trim()} onClick={onSave}>
          {text.save}
        </Button>
        <Button variant="plain" onClick={onClose}>
          {t.common.close}
        </Button>
      </div>
    </div>
  );
}
