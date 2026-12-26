import { useId, useState } from "react";
import { chats } from "@/app/layout";
import { useChoices } from "@/app/NewSession";
import css from "@/features/pulls/pulls.module.css";
import type { Session } from "@/lib/api";
import { useAction } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, Dialog, FailureNotice, Select } from "@/ui";
import { start } from "./issues";
import { reread } from "@/features/pulls/pulls";

const text = t.issues.dialog;

export function StartDialog({
  server,
  project,
  number,
  session,
  onStarted,
  onSession,
  onClose,
}: {
  server: string;
  project: string;
  number: number;
  /** Celle qui s'en est chargée entre-temps. */
  session: Session | undefined;
  onStarted: (session: Session) => void;
  onSession: (id: string) => void;
  onClose: () => void;
}) {
  const id = useId();
  const choices = useChoices(server).filter(({ kind, ready }) => ready && chats(kind));
  const [tool, setTool] = useState<string>();
  const [account, setAccount] = useState<string>();
  const [note, setNote] = useState("");
  const kinds = [...new Set(choices.map(({ kind }) => kind))];
  const kind = kinds.find((one) => one === tool) ?? kinds[0];
  const accounts = choices.filter((choice) => choice.kind === kind);
  // Le compte conseillé vient en premier : il est proposé, l'utilisateur décide.
  const chosen = accounts.find((choice) => choice.key === account) ?? accounts[0];
  const send = useAction(() => {
    if (kind !== "claude" && kind !== "codex") throw new Error("aucun outil");
    return start(server, project, number, {
      kind,
      account_id: chosen?.account ?? null,
      note: note.trim() || null,
    });
  });
  const submit = () => {
    if (chosen && !session && !send.isPending) {
      send.mutate(undefined, {
        // Refusé ou non, le ticket a pu changer de mains : on le relit.
        onSettled: () => void reread(server),
        onSuccess: (session) => {
          onClose();
          onStarted(session);
        },
      });
    }
  };
  return (
    <Dialog
      open
      onClose={onClose}
      title={text.title}
      footer={
        <>
          <Button variant="plain" onClick={onClose}>
            {t.common.cancel}
          </Button>
          {session && !send.isPending ? (
            <Button
              variant="primary"
              onClick={() => {
                onClose();
                onSession(session.id);
              }}
            >
              {t.issues.openSession}
            </Button>
          ) : (
            <Button variant="primary" busy={send.isPending} disabled={!chosen} onClick={submit}>
              {text.confirm}
            </Button>
          )}
        </>
      }
    >
      <div className={css.form}>
        <p>{text.what}</p>
        <p className={css.quiet}>{text.strangers}</p>
        {!chosen && <p className={css.caution}>{text.none}</p>}
        {kinds.length > 0 && (
          <Select label={text.tool} value={kind ?? ""} onChange={setTool}>
            {kinds.map((one) => (
              <option key={one} value={one}>
                {t.shell.session.kinds[one]}
              </option>
            ))}
          </Select>
        )}
        {accounts.length > 1 && (
          <Select label={text.account} value={chosen?.key ?? ""} onChange={setAccount}>
            {accounts.map((choice) => {
              const name = choice.limits?.account ?? choice.name;
              return (
                <option key={choice.key} value={choice.key}>
                  {choice.advice ? text.advised(name) : name}
                </option>
              );
            })}
          </Select>
        )}
        <div className={css.message}>
          <label htmlFor={id}>{text.note}</label>
          <textarea
            id={id}
            rows={3}
            maxLength={4000}
            value={note}
            placeholder={text.hint}
            onChange={(event) => setNote(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) submit();
            }}
          />
        </div>
        {send.error && <FailureNotice failure={send.error} />}
      </div>
    </Dialog>
  );
}
