import { ArrowLeft } from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";
import { useCan, useHome, useProjects } from "@/app/data";
import type { View } from "@/app/layout";
import { Page, Section } from "@/app/Page";
import { useUnready } from "@/app/Unready";
import { toolName } from "@/features/usage/Limits";
import { nameOf } from "@/features/usage/quotas";
import { useAccounts } from "@/features/tools/signIn";
import type { Project, Schemas } from "@/lib/api";
import { tilde } from "@/lib/format";
import { api, useAction, useApi, useLink } from "@/lib/server";
import { opening } from "@/lib/format";
import { t } from "@/lib/text";
import { Button, Dialog, Empty, FailureNotice } from "@/ui";
import { forget, planned, type Preset } from "./plan";
import { deviceZone, moment, outcomeText, rhythmText, toneOf } from "./rhythm";
import { RoutineForm, saveRoutines, settingsOf } from "./RoutineForm";
import css from "./routines.module.css";

const text = t.routines;

type Routine = Schemas["Routine"];

/** Dossier d'une tâche : le nom du projet, sinon son chemin. */
function placeOf(routine: Routine, projects: Project[], home: string | undefined): string {
  const path = routine.project_path ?? routine.cwd;
  if (path === home) return text.home;
  return projects.find((project) => project.path === path)?.name ?? tilde(path, home);
}

/** « tous les jours à 09:00, prochain passage demain à 09:00, atelier ». */
function summary(routine: Routine): string[] {
  const zone = routine.timezone === deviceZone() ? "" : ` (${text.zone(routine.timezone)})`;
  return [
    `${opening(rhythmText(routine.rhythm))}${zone}`,
    !routine.enabled
      ? text.off
      : routine.next_at_ms
        ? text.next(moment(routine.next_at_ms))
        : text.over,
  ];
}

/** Tâches que le serveur lance seul, à l'heure dite. */
export function RoutinesView({ server, onShow }: { server: string; onShow: (view: View) => void }) {
  const can = useCan(server);
  const routines = useApi<Routine[]>(
    server,
    "routines",
    can("routines") ? "/v1/routines" : null,
    // Un passage prévu change de ligne à l'heure dite, l'agent le signale ; les dates, elles, vieillissent.
    { refetchInterval: 60_000 },
  );
  const projects = useProjects(server).data ?? [];
  const home = useHome(server);
  const unready = useUnready(server, "routines", routines, text);
  const [preset] = useState<Preset | undefined>(planned);
  useEffect(forget, []);
  const [form, setForm] = useState<{ routine?: Routine; preset?: Preset } | undefined>(
    () => preset && { preset },
  );
  const [opened, setOpened] = useState<string>();
  const list = routines.data ?? [];
  const routine = list.find((item) => item.id === opened);

  // Le retour à la liste rend le focus à la ligne d'où l'on vient.
  const last = useRef<string>(undefined);
  useEffect(() => {
    if (opened) last.current = opened;
    else if (last.current) {
      document.getElementById(`routine-${last.current}`)?.focus();
      last.current = undefined;
    }
  }, [opened]);

  const toggle = useAction(async (wanted: Routine) => {
    try {
      await api(server, "PUT", `/v1/routines/${wanted.id}`, {
        ...settingsOf(wanted),
        enabled: !wanted.enabled,
      });
    } finally {
      await saveRoutines(server);
    }
  });
  const offline = useLink(server).state !== "online";

  const dialog = form && (
    <RoutineForm server={server} {...form} onClose={() => setForm(undefined)} />
  );

  if (routine) {
    return (
      <>
        <Detail
          key={routine.id}
          server={server}
          routine={routine}
          place={placeOf(routine, projects, home)}
          onBack={() => setOpened(undefined)}
          onEdit={() => setForm({ routine })}
          onShow={onShow}
        />
        {dialog}
      </>
    );
  }
  return (
    <Page
      title={t.shell.nav.routines}
      long
      actions={
        !unready &&
        list.length > 0 && (
          <Button variant="primary" onClick={() => setForm({})}>
            {text.add}
          </Button>
        )
      }
    >
      {unready}
      {!unready && routines.error && <FailureNotice failure={routines.error} />}
      {toggle.error && <FailureNotice failure={toggle.error} />}
      {opened && !unready && <p role="status">{text.gone}</p>}
      {!unready && list.length === 0 && (
        <Empty
          title={text.empty}
          action={
            <Button variant="primary" onClick={() => setForm({})}>
              {text.add}
            </Button>
          }
        >
          {text.emptyBody}
        </Empty>
      )}
      {!unready && list.length > 0 && (
        <ul className={css.list}>
          {list.map((item) => {
            const run = item.runs[0];
            return (
              <li key={item.id} data-off={!item.enabled || undefined}>
                <button type="button" id={`routine-${item.id}`} onClick={() => setOpened(item.id)}>
                  <strong>{item.name}</strong>
                  <span>{[...summary(item), placeOf(item, projects, home)].join(" · ")}</span>
                  {run && (
                    <span data-tone={toneOf(run)}>
                      {outcomeText(run)}, {moment(run.at_ms)}
                    </span>
                  )}
                </button>
                <input
                  type="checkbox"
                  role="switch"
                  className={css.switch}
                  aria-label={text.switch(item.name)}
                  checked={item.enabled}
                  disabled={offline}
                  onChange={() => !toggle.isPending && toggle.mutate(item)}
                />
              </li>
            );
          })}
        </ul>
      )}
      {dialog}
    </Page>
  );
}

function Detail({
  server,
  routine,
  place,
  onBack,
  onEdit,
  onShow,
}: {
  server: string;
  routine: Routine;
  place: string;
  onBack: () => void;
  onEdit: () => void;
  onShow: (view: View) => void;
}) {
  const [removing, setRemoving] = useState(false);
  const accounts = useAccounts(server).data?.accounts;
  const account = accounts?.find((one) =>
    routine.account_id ? one.id === routine.account_id : one.tool === routine.kind && one.default,
  );
  const several = (accounts?.filter((one) => one.tool === routine.kind).length ?? 0) > 1;
  const run = useAction(async () => {
    try {
      await api(server, "POST", `/v1/routines/${routine.id}/run`);
    } finally {
      await saveRoutines(server);
    }
  });
  const remove = useAction(async () => {
    await api(server, "DELETE", `/v1/routines/${routine.id}`);
    await saveRoutines(server);
  });
  const close = () => {
    setRemoving(false);
    remove.reset();
  };
  const tool = routine.kind === "codex" ? toolName("codex") : toolName("claude");
  return (
    <Page
      title={routine.name}
      long
      above={
        <Button variant="plain" onClick={onBack}>
          <ArrowLeft size={14} aria-hidden="true" />
          {text.back}
        </Button>
      }
    >
      <p className={css.facts}>
        {[
          ...summary(routine),
          place,
          several && account ? `${tool}, ${nameOf(account)}` : tool,
          routine.copy ? text.form.copy.toLowerCase() : "",
        ]
          .filter(Boolean)
          .join(" · ")}
      </p>
      <div className={css.actions}>
        <Button variant="primary" busy={run.isPending} onClick={() => run.mutate(undefined)}>
          {text.runNow}
        </Button>
        <Button onClick={onEdit}>{text.edit}</Button>
        <Button variant="danger" onClick={() => setRemoving(true)}>
          {text.remove}
        </Button>
      </div>
      {run.error && <FailureNotice failure={run.error} />}
      <Section title={text.request}>
        <p className={css.request}>{routine.text}</p>
      </Section>
      <Section title={text.runs}>
        {routine.runs.length === 0 ? (
          <p className={css.quiet}>{text.noRuns}</p>
        ) : (
          <ol className={css.runs}>
            {routine.runs.map((one) => (
              <li key={one.id}>
                <div>
                  <strong>{opening(moment(one.at_ms))}</strong>
                  <span data-tone={toneOf(one)}>{outcomeText(one)}</span>
                  {one.summary && <p>{one.summary}</p>}
                </div>
                {one.session_id && (
                  <Button onClick={() => onShow({ kind: "session", id: one.session_id! })}>
                    {text.openSession}
                  </Button>
                )}
              </li>
            ))}
          </ol>
        )}
      </Section>
      <Dialog
        open={removing}
        onClose={close}
        title={text.removeTitle(routine.name)}
        footer={
          <>
            <Button onClick={close} autoFocus>
              {t.common.cancel}
            </Button>
            <Button
              variant="danger"
              busy={remove.isPending}
              onClick={() =>
                remove.mutate(undefined, {
                  onSuccess: () => {
                    close();
                    onBack();
                  },
                })
              }
            >
              {text.remove}
            </Button>
          </>
        }
      >
        <p>{text.removeBody}</p>
        {remove.error && <FailureNotice failure={remove.error} />}
      </Dialog>
    </Page>
  );
}
