import { useState } from "react";
import { useHome, useProjects } from "@/app/data";
import { useNow } from "@/features/usage/data";
import { useChoices } from "@/app/NewSession";
import { chats } from "@/app/layout";
import type { Schemas } from "@/lib/api";
import { api, client, useAction, useLink } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, Dialog, FailureNotice, Field, Segments, Select } from "@/ui";
import type { Preset } from "./plan";
import { deviceZone, isoDay, localTime, moment, nextRun, WEEK } from "./rhythm";
import css from "./routines.module.css";

const text = t.routines.form;

type Routine = Schemas["Routine"];
type Settings = Schemas["RoutineSettings"];
type Kind = Schemas["Rhythm"]["type"];
type Weekday = Schemas["Weekday"];

export const saveRoutines = (server: string) =>
  client.invalidateQueries({ queryKey: [server, "routines"] });

/** Les réglages d'une tâche existante, tels que l'agent les attend. */
export const settingsOf = (routine: Routine): Settings => ({
  name: routine.name,
  text: routine.text,
  kind: routine.kind,
  cwd: routine.cwd,
  account_id: routine.account_id ?? null,
  copy: routine.copy ?? false,
  rhythm: routine.rhythm,
  timezone: routine.timezone,
  enabled: routine.enabled,
});

/** Le réglage d'une tâche, à lire comme une phrase : quoi, où, quand. */
export function RoutineForm({
  server,
  routine,
  preset,
  onClose,
}: {
  server: string;
  routine?: Routine | undefined;
  preset?: Preset | undefined;
  onClose: () => void;
}) {
  const projects = useProjects(server).data ?? [];
  const choices = useChoices(server).filter((choice) => chats(choice.kind));
  const offline = useLink(server).state !== "online";
  const [name, setName] = useState(routine?.name ?? preset?.name ?? "");
  const [request, setRequest] = useState(routine?.text ?? preset?.text ?? "");
  const [picked, setPicked] = useState<string | undefined>(
    routine ? (routine.account_id ?? routine.kind) : undefined,
  );
  const [cwd, setCwd] = useState(routine?.cwd ?? preset?.cwd);
  const [copy, setCopy] = useState(routine?.copy ?? false);
  const rhythm = routine?.rhythm;
  const [kind, setKind] = useState<Kind>(rhythm?.type ?? "weekly");
  const [days, setDays] = useState<Weekday[]>(rhythm?.type === "weekly" ? rhythm.days : WEEK);
  const [monthDay, setMonthDay] = useState(rhythm?.type === "monthly" ? rhythm.day : 1);
  const [date, setDate] = useState(() =>
    isoDay(rhythm?.type === "once" ? rhythm.at_ms : Date.now() + 86_400_000),
  );
  const [at, setAt] = useState(() => {
    if (!rhythm) return "09:00";
    if (rhythm.type !== "once") return rhythm.at;
    const then = new Date(rhythm.at_ms);
    return `${`${then.getHours()}`.padStart(2, "0")}:${`${then.getMinutes()}`.padStart(2, "0")}`;
  });
  const [checked, setChecked] = useState(false);
  const now = useNow();

  const chosen =
    choices.find((choice) => choice.key === picked || choice.account === picked) ?? choices[0];
  const home = useHome(server);
  const asked = cwd ?? projects[0]?.path ?? "~";
  // L’agent range le dossier personnel en toutes lettres.
  const where = asked === home ? "~" : asked;
  const project = projects.find((item) => item.path === where);
  const copyable = Boolean(project?.git?.head) || (routine?.copy === true && asked === routine.cwd);
  const zone = deviceZone();

  const wanted: Schemas["Rhythm"] | undefined = !at
    ? undefined
    : kind === "weekly"
      ? days.length
        ? { type: "weekly", days, at }
        : undefined
      : kind === "monthly"
        ? { type: "monthly", day: monthDay, at }
        : (() => {
            const at_ms = localTime(date, at);
            return at_ms === undefined ? undefined : { type: "once", at_ms };
          })();
  const next = wanted && nextRun(wanted);

  const save = useAction(async (settings: Settings) => {
    try {
      await (routine
        ? api(server, "PUT", `/v1/routines/${routine.id}`, settings)
        : api(server, "POST", "/v1/routines", settings));
    } finally {
      await saveRoutines(server);
    }
  });
  // Le code du terminal parle de « message » : ici, c'est la demande de la tâche.
  const failure =
    save.error?.code === "invalid_message"
      ? { ...save.error, code: "invalid_request_text" }
      : save.error;

  const submit = () => {
    setChecked(true);
    if (!name.trim() || !request.trim() || !wanted || !next || !chosen) return;
    if (save.isPending || offline) return;
    save.mutate(
      {
        name: name.trim(),
        text: request,
        kind: chosen.kind,
        account_id: chosen.account ?? null,
        cwd: where,
        copy: copy && copyable,
        rhythm: wanted,
        timezone: zone,
        enabled: routine?.enabled ?? true,
      },
      { onSuccess: onClose },
    );
  };

  return (
    <Dialog
      open
      onClose={onClose}
      title={routine ? text.editTitle : text.title}
      footer={
        <>
          <Button onClick={onClose}>{t.common.cancel}</Button>
          <Button
            variant="primary"
            type="submit"
            form="routine"
            busy={save.isPending}
            disabled={offline}
          >
            {routine ? text.save : text.submit}
          </Button>
        </>
      }
    >
      <form
        id="routine"
        className={css.form}
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          submit();
        }}
      >
        <Field
          label={text.name}
          value={name}
          maxLength={80}
          error={checked && !name.trim() ? text.nameMissing : null}
          onChange={(event) => setName(event.target.value)}
        />
        <label className={css.area}>
          <span>{text.text}</span>
          <textarea
            rows={2}
            value={request}
            aria-invalid={(checked && !request.trim()) || undefined}
            onChange={(event) => setRequest(event.target.value)}
          />
          {checked && !request.trim() && <small role="alert">{text.textMissing}</small>}
        </label>
        <div className={css.pair}>
          <Select label={text.tool} value={chosen?.key ?? ""} onChange={setPicked}>
            {choices.map((choice) => (
              <option key={choice.key} value={choice.key}>
                {choice.name}
              </option>
            ))}
          </Select>
          <Select label={text.project} value={where} onChange={setCwd}>
            {projects.map((item) => (
              <option key={item.id} value={item.path}>
                {item.name}
              </option>
            ))}
            {!project && where !== "~" && <option value={where}>{where}</option>}
            <option value="~">{t.routines.home}</option>
          </Select>
        </div>
        {copyable && (
          <div className={css.group}>
            <Segments
              label={text.where}
              value={copy ? "copy" : "here"}
              options={[
                { value: "here", label: text.here },
                { value: "copy", label: text.copy },
              ]}
              onChange={(value) => setCopy(value === "copy")}
            />
            {copy && <p>{text.copyHint}</p>}
          </div>
        )}
        <div className={css.group}>
          <Segments
            label={text.rhythm}
            value={kind}
            options={(["once", "weekly", "monthly"] as const).map((value) => ({
              value,
              label: text.rhythms[value],
            }))}
            onChange={setKind}
          />
          {kind === "weekly" && (
            <fieldset className={css.week}>
              <legend className="visually-hidden">{text.days}</legend>
              {WEEK.map((day, index) => (
                <label key={day}>
                  <input
                    type="checkbox"
                    aria-label={t.routines.days[index]}
                    checked={days.includes(day)}
                    onChange={(event) =>
                      setDays((now) =>
                        event.target.checked
                          ? WEEK.filter((other) => other === day || now.includes(other))
                          : now.filter((other) => other !== day),
                      )
                    }
                  />
                  <span aria-hidden="true">{t.routines.days[index]?.slice(0, 3)}</span>
                </label>
              ))}
            </fieldset>
          )}
          <div className={css.times}>
            {kind === "once" && (
              <Field
                label={text.date}
                type="date"
                min={isoDay(now)}
                value={date}
                onChange={(event) => setDate(event.target.value)}
              />
            )}
            {kind === "monthly" && (
              <Select
                label={text.monthDay}
                value={`${monthDay}`}
                onChange={(value) => setMonthDay(Number(value))}
              >
                {Array.from({ length: 31 }, (_, index) => (
                  <option key={index + 1} value={index + 1}>
                    {index === 0 ? "1er" : index + 1}
                  </option>
                ))}
              </Select>
            )}
            <Field
              label={text.time}
              type="time"
              value={at}
              error={checked && !at ? text.timeMissing : null}
              onChange={(event) => setAt(event.target.value)}
            />
          </div>
          {kind === "monthly" && monthDay >= 29 && <p>{text.shortMonth}</p>}
          {routine && routine.timezone !== zone && <p>{text.otherZone(routine.timezone, zone)}</p>}
          {!routine && <p>{text.permissions}</p>}
        </div>
        {failure && <FailureNotice failure={failure} />}
        <p className={css.preview} role="status">
          {kind === "weekly" && days.length === 0
            ? text.daysMissing
            : next
              ? text.preview(moment(next))
              : kind === "once" && wanted
                ? text.past
                : text.noPreview}
        </p>
      </form>
    </Dialog>
  );
}
