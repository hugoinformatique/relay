import { useId, useState } from "react";
import type { PullDetail, Schemas } from "@/lib/api";
import { api, useAction } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, Dialog, FailureNotice, Segments, Select } from "@/ui";
import { approved, reread, usePulls } from "./pulls";
import css from "./pulls.module.css";

type Verdict = Schemas["PullVerdict"];
type Method = Schemas["MergeMethod"];

interface Props {
  server: string;
  project: string;
  pull: PullDetail;
  open: boolean;
  onClose: () => void;
}

/** L'avis porte sur le commit affiché : ce qui a été poussé depuis n'est pas approuvé. */
export function OpinionDialog({ server, project, pull, open, onClose }: Props) {
  const text = t.pulls.opinion;
  const id = useId();
  const me = usePulls(server).data?.me ?? undefined;
  const [chosen, setChosen] = useState<Verdict>();
  const [body, setBody] = useState("");
  const verdict = pull.mine ? "comment" : (chosen ?? "approve");
  const send = useAction(() =>
    api(server, "POST", `/v1/projects/${project}/pulls/${pull.number}/reviews`, {
      verdict,
      body,
      head: pull.head,
    }),
  );
  const close = () => {
    send.reset();
    onClose();
  };
  const done = () => {
    setBody("");
    close();
    void reread(server);
  };
  return (
    <Dialog
      open={open}
      onClose={close}
      title={text.title}
      footer={
        <>
          <Button variant="plain" onClick={close}>
            {t.common.cancel}
          </Button>
          <Button
            variant="primary"
            busy={send.isPending}
            disabled={verdict !== "approve" && !body.trim()}
            onClick={() => send.mutate(undefined, { onSuccess: done })}
          >
            {text.send}
          </Button>
        </>
      }
    >
      <div className={css.form}>
        {pull.mine ? (
          <p className={css.quiet}>{text.own}</p>
        ) : (
          <Segments
            label={text.label}
            value={verdict}
            options={(["approve", "request_changes", "comment"] as const).map((value) => ({
              value,
              label: text.verdicts[value],
            }))}
            onChange={setChosen}
          />
        )}
        <div className={css.message}>
          <label htmlFor={id}>{verdict === "approve" ? text.optional : text.body}</label>
          <textarea
            id={id}
            rows={5}
            value={body}
            placeholder={text.hint[verdict]}
            onChange={(event) => setBody(event.target.value)}
          />
        </div>
        <p className={css.quiet}>{text.signed(me)}</p>
        {send.error && <FailureNotice failure={send.error} />}
      </div>
    </Dialog>
  );
}

export function MergeDialog({ server, project, pull, open, onClose }: Props) {
  const text = t.pulls.merge;
  const [chosen, setChosen] = useState<Method>();
  const method = chosen ?? pull.methods[0] ?? "merge";
  const merge = useAction(() =>
    api<Schemas["Merged"]>(server, "POST", `/v1/projects/${project}/pulls/${pull.number}/merge`, {
      method,
      head: pull.head,
    }),
  );
  const close = () => {
    merge.reset();
    onClose();
  };
  const done = () => {
    close();
    // Le projet reçoit de nouveaux commits, et cette page montre l'état relu sur GitHub.
    void reread(server);
  };
  return (
    <Dialog
      open={open}
      onClose={close}
      title={text.title(pull.base)}
      footer={
        <>
          <Button variant="plain" onClick={close}>
            {t.common.cancel}
          </Button>
          <Button
            variant="primary"
            busy={merge.isPending}
            onClick={() => merge.mutate(undefined, { onSuccess: done })}
          >
            {text.confirm}
          </Button>
        </>
      }
    >
      <div className={css.form}>
        <p>{text.body(pull.commits ?? undefined, pull.base)}</p>
        {pull.merge === "unstable" && <p className={css.caution}>{text.unstable}</p>}
        {!approved(pull) && <p className={css.caution}>{text.unread}</p>}
        {pull.methods.length > 1 && (
          <Select
            label={text.method}
            value={method}
            onChange={(value) => setChosen(value as Method)}
          >
            {pull.methods.map((one) => (
              <option key={one} value={one}>
                {text.methods[one]}
              </option>
            ))}
          </Select>
        )}
        {merge.error && <FailureNotice failure={merge.error} />}
      </div>
    </Dialog>
  );
}
