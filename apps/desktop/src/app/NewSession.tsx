import { GitFork, Plus } from "@phosphor-icons/react";
import { useState } from "react";
import { prepare } from "@/features/chat/Composer";
import { Effort } from "@/features/effort/Effort";
import { resolve, useLaunchOptions, type Picked } from "@/features/effort/choice";
import { useAssistants } from "@/features/tools/Assistants";
import { useAccounts } from "@/features/tools/signIn";
import { useTools } from "@/features/tools/ToolList";
import { KindIcon } from "@/features/tools/icons";
import type { Advice, Reading } from "@/features/usage/advice";
import { QuotaRest } from "@/features/usage/Quota";
import { nameOf, useQuotas, why } from "@/features/usage/quotas";
import type { Project, Session, SessionKind } from "@/lib/api";
import { api, useAction, useLink } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, Dialog, FailureNotice, Field, MenuItem, Notice, Segments, Select } from "@/ui";
import { Drop } from "@/ui/Water";
import { useCan, useHealth } from "./data";
import { chats, readsAssistant, type Mode } from "./layout";
import css from "./shell.module.css";

const text = t.shell.session;
const KINDS = ["claude", "codex"] as const;

/** Dans le dossier du projet, dans une copie à elle, ou à la tête d'agents qui ont chacun la leur. */
export type Place = "here" | "copy" | "team";

export interface Launch {
  kind: SessionKind;
  /** Outil du catalogue, pour le genre `assistant`. */
  assistant?: string;
  cwd?: string;
  place?: Place;
  /** Nom de la copie, qui donne celui de sa branche. */
  copy?: string;
  /** Branche locale d'où part la copie, au lieu de la branche principale du dépôt distant. */
  base?: string;
  account?: string;
  /** Affichage choisi au lancement ; sinon, le dernier utilisé. */
  mode?: Mode;
  /** Message proposé dans la conversation, à relire avant de l'envoyer. */
  draft?: string;
  /** Première demande, envoyée par l'agent dès que l'outil est prêt. */
  prompt?: string;
  model?: string | undefined;
  effort?: string | undefined;
}

interface Choice {
  key: string;
  kind: SessionKind;
  assistant?: string;
  name: string;
  account: string | undefined;
  /** Installé ou non ; `undefined` tant que la liste des outils n'est pas lue. */
  ready: boolean | undefined;
  /** Ce qui reste au compte, pour Claude Code et Codex. */
  limits?: { account: string; reading: Reading; refused: boolean };
  /** Présent sur le compte conseillé de son outil. */
  advice?: Advice;
}

export function useLaunch(
  server: string,
  onOpen: (session: Session, mode: Mode | undefined) => void,
) {
  // Partie de la branche principale à jour, si l'agent sait le faire.
  const fresh = useCan(server)("projects.copies.base");
  return useAction(async (wanted: Launch) => {
    const { kind, assistant, cwd, place, copy, base, account, mode, draft } = wanted;
    const { prompt, model, effort } = wanted;
    const session = await api<Session>(server, "POST", "/v1/sessions", {
      kind,
      assistant: assistant ?? null,
      cwd: cwd ?? null,
      copy:
        place === "copy" ? { name: copy ?? null, ...(base ? { base } : fresh && { fresh }) } : null,
      team: place === "team",
      account_id: account ?? null,
      ...(prompt && { prompt }),
      ...(model && { model }),
      ...(effort && { effort }),
    });
    if (draft) prepare(session.id, draft);
    onOpen(session, mode);
    return session;
  });
}

/** Ce qui peut être ouvert sur ce serveur : les outils installés, leurs comptes et un terminal. */
export function useChoices(server: string): Choice[] {
  const tools = useTools(server).data;
  const quotas = useQuotas(server);
  const accounts = useAccounts(server).data?.accounts;
  const others = useAssistants(server).data?.filter((other) => other.installed) ?? [];
  const main = KINDS.flatMap((kind): Choice[] => {
    const name = text.kinds[kind];
    const ready = tools && (tools.find((tool) => tool.id === kind)?.installed ?? false);
    const own = accounts?.filter((account) => account.tool === kind) ?? [];
    const limits = (id: string, label: string) => ({
      account: label,
      reading: quotas.reading(id),
      refused: quotas.refused(id),
    });
    if (own.length < 2) {
      const [only] = own;
      return [
        {
          key: kind,
          kind,
          name,
          account: only?.id,
          ready,
          limits: only && limits(only.id, only.label),
        },
      ];
    }
    const advice = quotas.advice(kind);
    const place = quotas.order(kind);
    return own
      .map((account) => ({
        key: account.id,
        kind,
        name: `${name}${t.format.comma}${nameOf(account)}`,
        account: account.id,
        ready,
        limits: limits(account.id, nameOf(account)),
        advice: advice?.accountId === account.id ? advice : undefined,
      }))
      .sort((a, b) => place(a.account) - place(b.account));
  });
  const plain = { account: undefined, ready: true };
  return [
    ...main,
    ...others.map(({ id, name }): Choice => ({
      key: `assistant-${id}`,
      kind: "assistant",
      assistant: id,
      name,
      ...plain,
    })),
    { key: "shell", kind: "shell", name: text.kinds.shell, ...plain },
  ];
}

/** Un agent plus ancien ignorerait ce choix et ouvrirait la session dans le dossier. */
function usePlaces(server: string): Place[] {
  const known = useHealth(server).data?.capabilities ?? [];
  return [
    "here",
    ...(known.includes("projects.copies") ? (["copy"] as const) : []),
    ...(known.includes("team") ? (["team"] as const) : []),
  ];
}

export function NewSessionItems({
  server,
  cwd,
  launch,
  onInstall,
  onApart,
}: {
  server: string;
  cwd: string | undefined;
  launch: (launch: Launch) => void;
  onInstall: () => void;
  /** Absent si ce dossier ne peut pas être copié. */
  onApart: (() => void) | undefined;
}) {
  const choices = useChoices(server);
  const copies = usePlaces(server).includes("copy");
  return (
    <>
      {choices.map((choice) => (
        <MenuItem
          key={choice.key}
          icon={<KindIcon of={choice} />}
          onSelect={() =>
            choice.ready === false
              ? onInstall()
              : launch({
                  kind: choice.kind,
                  assistant: choice.assistant,
                  cwd,
                  account: choice.account,
                })
          }
        >
          {choice.name}
          {choice.ready === false && `${t.format.comma}${text.toInstall}`}
          {choice.advice && <small className={css.advised}> {t.usage.quota.advised}</small>}
        </MenuItem>
      ))}
      {onApart && copies && (
        <MenuItem icon={<GitFork size={16} aria-hidden="true" />} onSelect={onApart}>
          {text.apart}
        </MenuItem>
      )}
      <MenuItem icon={<Plus size={16} aria-hidden="true" />} onSelect={onInstall}>
        {text.otherTool}
      </MenuItem>
    </>
  );
}

export function NewSessionDialog({
  server,
  projects,
  project,
  apart = false,
  mode,
  launch,
  onInstall,
  onClose,
}: {
  server: string;
  projects: Project[];
  project: Project | undefined;
  /** Ouverte pour travailler dans une copie. */
  apart?: boolean;
  mode: Mode;
  launch: ReturnType<typeof useLaunch>;
  onInstall: () => void;
  onClose: () => void;
}) {
  const choices = useChoices(server);
  // Les barres et la phrase suivent la même heure que le classement.
  const { now } = useQuotas(server, true);
  const [where, setWhere] = useState(project?.path ?? "");
  const [picked, setPicked] = useState<string>();
  const [shown, setShown] = useState(mode);
  const [wished, setWished] = useState<Place>(apart ? "copy" : "here");
  const [copy, setCopy] = useState("");
  const places = usePlaces(server);
  const offline = useLink(server).state === "offline";
  const assistants = useCan(server)("chat.assistants");
  const fresh = useCan(server)("projects.copies.base");
  const chosen = choices.find((choice) => choice.key === picked) ?? choices[0];
  // Une copie part du dernier commit : sans commit, il n'y a rien à copier.
  const git = projects.find((item) => item.path === where)?.git;
  const possible = places.filter(
    (place) =>
      place === "here" || (git?.head && (place === "copy" || (chosen && chats(chosen.kind)))),
  );
  const place = possible.includes(wished) ? wished : "here";
  const talks = chosen && (chats(chosen.kind) || (assistants && readsAssistant(chosen.assistant)));
  const [request, setRequest] = useState("");
  const [pick, setPick] = useState<Picked>({});
  const asks = useCan(server)("sessions.prompt") && talks;
  const { options, usual } = useLaunchOptions(
    server,
    talks && chosen.ready
      ? {
          kind: chosen.kind,
          assistant: chosen.assistant,
          account: chosen.account,
          cwd: where || undefined,
          model: pick.model,
          text: asks ? request : "",
        }
      : undefined,
  );
  // Les niveaux et le modèle sont ceux d'un outil : en changer efface le choix.
  const choose = (key: string) => {
    if (key !== chosen?.key) setPick({});
    setPicked(key);
  };
  const changes = git ? git.modified + git.staged + git.untracked + git.conflicted : 0;
  const start = (base?: string) => {
    if (!chosen || launch.isPending) return;
    // Liste pas encore lue : l'agent refuse lui-même un outil absent, et le dit.
    if (chosen.ready === false) {
      onInstall();
      return;
    }
    launch.mutate(
      {
        kind: chosen.kind,
        assistant: chosen.assistant,
        cwd: where || undefined,
        place,
        copy,
        base,
        account: chosen.account,
        mode: talks ? shown : undefined,
        prompt: asks ? request.trim() : undefined,
        model: talks ? pick.model : undefined,
        effort: talks ? resolve(options?.effort, pick.effort).sent : undefined,
      },
      { onSuccess: onClose },
    );
  };
  // Dépôt distant illisible : l'utilisateur peut choisir de partir de ce que le serveur a déjà.
  const local =
    launch.error?.code === "fetch_failed" && place === "copy"
      ? (git?.branch ?? undefined)
      : undefined;
  const move = (step: number) => {
    const at = choices.findIndex((choice) => choice.key === chosen?.key);
    const next = choices[(at + step + choices.length) % choices.length];
    if (!next) return;
    choose(next.key);
    document.getElementById(`choice-${next.key}`)?.focus();
  };
  return (
    <Dialog
      open
      onClose={onClose}
      title={text.new}
      footer={
        <>
          <Button onClick={onClose}>{t.common.cancel}</Button>
          <Button
            variant="primary"
            type="submit"
            form="new-session"
            busy={launch.isPending}
            disabled={offline}
          >
            {text.open}
          </Button>
        </>
      }
    >
      <form
        id="new-session"
        className={css.form}
        onSubmit={(event) => {
          event.preventDefault();
          start();
        }}
      >
        <div
          className={css.choices}
          role="radiogroup"
          aria-label={text.what}
          onKeyDown={(event) => {
            const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
            if (!step) return;
            event.preventDefault();
            move(step);
          }}
        >
          <Drop selector="[aria-checked=true]" />
          {choices.map((choice) => (
            <button
              key={choice.key}
              id={`choice-${choice.key}`}
              type="button"
              role="radio"
              className={css.choice}
              aria-checked={choice.key === chosen?.key}
              aria-label={t.format.list([
                choice.name,
                choice.advice && t.usage.quota.advised,
                choice.ready === false && text.toInstall,
              ])}
              aria-describedby={
                [
                  choice.advice && `choice-${choice.key}-reason`,
                  choice.ready && choice.limits && `choice-${choice.key}-limits`,
                ]
                  .filter(Boolean)
                  .join(" ") || undefined
              }
              tabIndex={choice.key === chosen?.key ? 0 : -1}
              autoFocus={choice.key === chosen?.key}
              onClick={() => choose(choice.key)}
              onDoubleClick={(event) => event.currentTarget.form?.requestSubmit()}
            >
              <KindIcon of={choice} size={18} />
              <span>{choice.name}</span>
              {choice.ready === false && <small>{text.toInstall}</small>}
              {choice.ready && choice.limits && (
                <span className={css.limits}>
                  <QuotaRest id={`choice-${choice.key}-limits`} {...choice.limits} now={now} />
                </span>
              )}
              {choice.advice && (
                <small id={`choice-${choice.key}-reason`} className={css.reason}>
                  {why(choice.advice, now)}
                </small>
              )}
            </button>
          ))}
        </div>
        {asks && (
          <div className={css.prompt}>
            <label htmlFor="new-session-prompt">{t.effort.prompt}</label>
            <textarea
              id="new-session-prompt"
              rows={2}
              value={request}
              placeholder={t.effort.promptHint}
              onChange={(event) => setRequest(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
                  event.currentTarget.form?.requestSubmit();
                }
              }}
            />
          </div>
        )}
        {talks && (
          <Effort
            key={`${chosen.kind}${chosen.assistant ?? ""}`}
            options={options}
            usual={usual}
            tool={chosen.assistant ? chosen.name : text.kinds[chosen.kind]}
            picked={pick}
            onChange={setPick}
            withModel
          />
        )}
        {talks && (
          <Segments
            label={text.mode}
            value={shown}
            options={(["chat", "terminal"] as Mode[]).map((value) => ({
              value,
              label: text.modes[value],
            }))}
            onChange={setShown}
          />
        )}
        <Select label={text.where} value={where} onChange={setWhere}>
          <option value="">{text.noProject}</option>
          {projects.map((item) => (
            <option key={item.id} value={item.path}>
              {item.name}
            </option>
          ))}
        </Select>
        {possible.length > 1 && (
          <div className={css.place}>
            <Segments
              label={text.place}
              value={place}
              options={possible.map((value) => ({ value, label: text.places[value] }))}
              onChange={setWished}
            />
            <p role="status">{text.placeHint[place](changes, fresh)}</p>
            {place === "copy" && (
              <Field
                label={text.copyName}
                latin
                placeholder={text.copyExample}
                value={copy}
                onChange={(event) => setCopy(event.target.value)}
              />
            )}
          </div>
        )}
        {offline ? (
          <Notice tone="warn" title={t.shell.link.offlineTitle}>
            {t.shell.link.offlineNew}
          </Notice>
        ) : (
          launch.error && (
            <FailureNotice failure={launch.error}>
              {local && (
                <Button className={css.local} onClick={() => start(local)}>
                  <span>{text.copyLocal(local)}</span>
                </Button>
              )}
            </FailureNotice>
          )
        )}
      </form>
    </Dialog>
  );
}
