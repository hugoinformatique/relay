import { useMutation, useQuery } from "@tanstack/react-query";
import type { InstallPlan, Server } from "@/lib/api";
import { t } from "@/lib/text";
import { call, type Failure } from "@/lib/transport";
import { Button, Disclosure, FailureNotice, Notice, Spinner } from "@/ui";
import { NeedsNotice } from "../tools/NeedsNotice";
import { Checks, states, useProgress } from "./progress";
import { Step } from "./Setup";
import css from "./setup.module.css";

const text = t.setup.agent;
const STEPS = ["send", "install", "clean", "check"] as const;

export function AgentStep({ server, onNext }: { server: Server; onNext: () => Promise<void> }) {
  const [progress, clear] = useProgress(server.id);
  const plan = useQuery<InstallPlan, Failure>({
    queryKey: [server.id, "plan"],
    queryFn: () => call<InstallPlan>("install_plan", { server: server.id }),
    gcTime: 0,
  });
  const install = useMutation<string[], Failure>({
    mutationFn: () => {
      clear();
      return call<string[]>("install_run", { server: server.id });
    },
  });

  if (!plan.data) {
    return (
      <Step title={text.title} intro={text.intro}>
        {plan.error ? (
          <FailureNotice
            failure={plan.error}
            action={
              <Button onClick={() => void plan.refetch()} busy={plan.isFetching}>
                {t.common.retry}
              </Button>
            }
          />
        ) : (
          <Spinner />
        )}
      </Step>
    );
  }

  const { steps, notes, size } = plan.data;
  const check = states(STEPS, progress, install.isPending, install.isError);
  const typed = steps.flatMap((step) => step.commands).join("\n\n");
  const then = steps.flatMap((step) => step.details).join("\n");
  // Déjà signalé avant de commencer : inutile de le répéter après.
  const warnings = (install.data ?? []).filter((note) => note !== "no_systemd");
  return (
    <Step title={install.isSuccess ? text.done : text.title} intro={text.intro}>
      {[...(install.isSuccess ? [] : notes), ...warnings].map((id) => {
        const note = text.notes[id];
        return (
          note && (
            <Notice key={id} tone={id === "already_installed" ? "info" : "warn"} title={note.title}>
              {note.body}
            </Notice>
          )
        );
      })}
      {install.isSuccess && <NeedsNotice server={server.id} />}
      <Checks
        items={STEPS.map((id) => ({
          id,
          label: text.steps[id],
          state: check[id],
          note: id === "send" ? text.size(t.common.megabytes(size)) : undefined,
        }))}
      />
      <Disclosure label={text.show}>
        <div className={css.detail}>
          <p>{text.typed}</p>
          <pre className={css.lines}>{typed}</pre>
          <p>{text.then}</p>
          <pre className={css.lines}>{then}</pre>
        </div>
      </Disclosure>
      {install.error && (
        <>
          <FailureNotice failure={install.error} />
          {progress.install === "undone" && <p className={css.note}>{text.undone}</p>}
        </>
      )}
      <div className={css.actions}>
        {install.isSuccess ? (
          <Button variant="primary" size="large" onClick={onNext} autoFocus>
            {t.common.continue}
          </Button>
        ) : (
          <Button
            variant="primary"
            size="large"
            busy={install.isPending}
            onClick={() => install.mutate()}
          >
            {install.isError ? text.again : text.submit}
          </Button>
        )}
      </div>
    </Step>
  );
}
