import { useState } from "react";
import { JobProgress } from "@/features/tools/JobProgress";
import { TerminalDialog } from "@/features/tools/TerminalDialog";
import type { Job, Pulls, Session } from "@/lib/api";
import { api, useAction, useJob } from "@/lib/server";
import { t } from "@/lib/text";
import { transport } from "@/lib/transport";
import { Button, FailureNotice } from "@/ui";
import { reread, usePulls } from "./pulls";
import css from "./pulls.module.css";

const text = t.pulls.access;

/** Ce qui manque pour lire GitHub, et le bouton qui le règle. */
export function Access({
  server,
  access,
  signIn,
  none = { title: text.noneTitle, body: text.noneBody },
}: {
  server: string;
  access: Pulls["access"];
  signIn: GitHubSignIn;
  /** Ce que dit l'écran quand aucun projet n'est sur GitHub. */
  none?: { title: string; body: string };
}) {
  if (access === "tool_missing") return <Install server={server} />;
  if (access === "signed_out") return <SignIn signIn={signIn} />;
  return <Lead title={none.title} body={none.body} />;
}

export function Lead({ title, body }: { title: string; body: string }) {
  return (
    <div className={css.verdict} role="status">
      <h2>{title}</h2>
      <p>{body}</p>
    </div>
  );
}

function Install({ server }: { server: string }) {
  const [started, setStarted] = useState<string>();
  const job = useJob(server, started);
  const install = useAction(() => api<Job>(server, "POST", "/v1/github/install"));
  const running = install.isPending || job?.state === "running";
  // Une fois gh posé, la liste relue passe d'elle-même à l'étape suivante.
  usePulls(server, started ? 2000 : undefined);
  return (
    <>
      <Lead title={text.missingTitle} body={text.missingBody} />
      {install.error && <FailureNotice failure={install.error} />}
      {job && job.state !== "succeeded" && <JobProgress job={job} name={text.tool} />}
      <div>
        <Button
          variant="primary"
          busy={running}
          onClick={() => install.mutate(undefined, { onSuccess: ({ id }) => setStarted(id) })}
        >
          {text.install}
        </Button>
      </div>
    </>
  );
}

function SignIn({ signIn }: { signIn: GitHubSignIn }) {
  return (
    <>
      <Lead title={text.signedOutTitle} body={text.signedOutBody} />
      {signIn.error && <FailureNotice failure={signIn.error} />}
      <div>
        <Button variant="primary" busy={signIn.pending} onClick={signIn.start}>
          {text.signIn}
        </Button>
      </div>
    </>
  );
}

export type GitHubSignIn = ReturnType<typeof useGitHubSignIn>;

/**
 * Connexion à GitHub dans un vrai terminal : Relay n'en voit pas le code. Elle vit hors de la liste, qui
 * change dès que GitHub répond.
 */
export function useGitHubSignIn(server: string) {
  const [session, setSession] = useState<Session>();
  const access = usePulls(server, session ? 3000 : undefined).data?.access;
  const login = useAction(() => api<Session>(server, "POST", "/v1/github/login"));
  const done = access === "ready";
  const close = () => {
    if (session) {
      void api(server, "DELETE", `/v1/sessions/${session.id}`).catch(() => undefined);
    }
    setSession(undefined);
    void reread(server);
  };
  return {
    start: () => login.mutate(undefined, { onSuccess: setSession }),
    pending: login.isPending,
    error: login.error,
    terminal: session && (
      <TerminalDialog
        server={server}
        session={session}
        title={done ? text.done : text.terminal}
        help={text.help}
        action={
          <Button
            onClick={() =>
              void transport().then((app) => app.openUrl("https://github.com/login/device"))
            }
          >
            {text.open}
          </Button>
        }
        done={done}
        onClose={close}
      />
    ),
  };
}
