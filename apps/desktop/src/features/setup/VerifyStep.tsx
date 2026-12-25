import { useMutation } from "@tanstack/react-query";
import type { Server } from "@/lib/api";
import { t } from "@/lib/text";
import { call, type Failure } from "@/lib/transport";
import { Button, FailureNotice } from "@/ui";
import { Checks, states, useProgress } from "./progress";
import { Step } from "./Setup";
import css from "./setup.module.css";

const text = t.setup.verify;
const STEPS = ["open", "write", "cut", "resume"] as const;

export function VerifyStep({
  server,
  onReady,
  onDone,
}: {
  server: Server;
  onReady: () => void;
  onDone: () => void;
}) {
  const [progress, clear] = useProgress(server.id);
  const verify = useMutation<string, Failure>({
    mutationFn: () => {
      clear();
      return call<string>("verify_run", { server: server.id });
    },
    onSuccess: onReady,
  });
  const check = states(STEPS, progress, verify.isPending, verify.isError);
  return (
    <Step
      title={verify.isSuccess ? text.done : text.title}
      intro={verify.isSuccess ? text.doneBody : text.intro}
    >
      <Checks items={STEPS.map((id) => ({ id, label: text.steps[id], state: check[id] }))} />
      {verify.error && <FailureNotice failure={verify.error} />}
      {verify.isSuccess && <p className={css.note}>{text.phone}</p>}
      <div className={css.actions}>
        {verify.isSuccess ? (
          <Button variant="primary" size="large" onClick={onDone} autoFocus>
            {text.finish}
          </Button>
        ) : (
          <Button
            variant="primary"
            size="large"
            busy={verify.isPending}
            onClick={() => verify.mutate()}
          >
            {verify.isError ? t.common.retry : text.submit}
          </Button>
        )}
      </div>
    </Step>
  );
}
