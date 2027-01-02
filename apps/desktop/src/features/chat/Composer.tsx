import {
  ArrowUp,
  BookmarkSimple,
  ImageSquare,
  ListPlus,
  Microphone,
  Paperclip,
  Stop,
  X,
} from "@phosphor-icons/react";
import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
  type KeyboardEvent,
  type ReactNode,
} from "react";
import { PromptDialog } from "@/features/prompts/PromptDialog";
import { PromptPicker } from "@/features/prompts/PromptPicker";
import { added, usePrompts } from "@/features/prompts/prompts";
import { insert, useDictation, useVoice } from "@/features/voice/dictation";
import { VoiceBar } from "@/features/voice/VoiceBar";
import { VoiceDialog } from "@/features/voice/VoiceDialog";
import { useCan } from "@/app/data";
import type { ChatCommand } from "@/lib/api";
import { weight } from "@/lib/format";
import { useAction, useLink } from "@/lib/server";
import { hold, kept } from "@/lib/kept";
import { bare } from "@/lib/language";
import { t } from "@/lib/text";
import { Button, FailureNotice, IconButton, Spinner } from "@/ui";
import { claimFocus } from "@/ui/focus";
import css from "./chat.module.css";
import { useCommands } from "./data";
import { dropped, useTray, type Attachment } from "./images";
import { Comeback, Waiting, type Line, type Queued } from "./Queue";
import { Waits, type Watching } from "./Waits";

const text = t.chat.composer;
const TALLEST = 200;
const LISTED = 60;
const DRAFTS = "merja:drafts";

/** Brouillons et messages passés, le temps de la fenêtre. Un changement de langue la recharge : ils y survivent. */
const drafts = new Map<string, string>(kept(DRAFTS));
hold(DRAFTS, () => drafts);
const listeners = new Set<() => void>();
const past = new Map<string, string[]>();

/** Message déjà écrit dans une session qui s'ouvre. Il ne part que si on l'envoie. */
export const prepare = (session: string, text: string) => {
  drafts.set(session, bare(text));
  for (const listener of listeners) listener();
};

function listenDrafts(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Ce qui attend d'être envoyé. */
export const draftOf = (session: string) => drafts.get(session) ?? "";

/** Ajoute à ce qui attend déjà d'être envoyé. */
export const addDraft = (session: string, text: string) =>
  prepare(session, [drafts.get(session)?.trim(), text].filter(Boolean).join("\n\n"));

/** Retire un passage ajouté, s'il n'a pas été retouché depuis. */
export const dropDraft = (session: string, added: string) => {
  const text = bare(added);
  const draft = drafts.get(session);
  if (draft?.includes(text)) prepare(session, draft.replace(text, "").trim());
};

/** Vrai quand un message non envoyé attend déjà : on ne l'écrase pas. */
export const drafted = (session: string) => Boolean(drafts.get(session)?.trim());

/** Commandes qui commencent par ce qui est tapé, puis celles qui le contiennent. */
export function matching(commands: ChatCommand[], typed: string): ChatCommand[] {
  const wanted = typed.toLowerCase();
  const starts = commands.filter(({ name }) => name.toLowerCase().startsWith(wanted));
  const contains = commands.filter(
    (command) => !starts.includes(command) && command.name.toLowerCase().includes(wanted),
  );
  return [...starts, ...contains].slice(0, LISTED);
}

export function Composer({
  server,
  session,
  folders,
  tool,
  active,
  busy,
  line,
  waits,
  limit,
  above,
  onContinue,
  onSend,
  onInterrupt,
  onTerminal,
  stopKey = true,
}: {
  server: string;
  session: string;
  /** Projet et dossier de la session, pour les demandes enregistrées. */
  folders: string[];
  tool: string;
  active: boolean;
  busy: boolean;
  /** Demandes à la suite. */
  line: Line;
  /** Ce que Merja surveille. */
  waits: Watching;
  /** Limite du compte atteinte, et l'heure de son retour si elle est connue. */
  limit: { until: number | null } | undefined;
  /** Ce que la conversation demande de voir avant d'écrire. */
  above?: ReactNode;
  onContinue?: (() => void) | undefined;
  /** `later` : à la suite, plutôt que tout de suite. */
  onSend: (message: { text: string; images: Attachment[]; later: boolean }) => Promise<void>;
  onInterrupt: () => Promise<unknown>;
  onTerminal: () => void;
  /** Faux quand Échap sert à autre chose : le bouton ne l'annonce plus. */
  stopKey?: boolean;
}) {
  const field = useRef<HTMLTextAreaElement>(null);
  const picker = useRef<HTMLInputElement>(null);
  const { images, failure: refused, tray } = useTray(server, session);
  // Un autre écran peut préparer un brouillon pendant que celui-ci est caché.
  const value = useSyncExternalStore(listenDrafts, () => drafts.get(session) ?? "");
  const [picked, setPicked] = useState(0);
  const [closed, setClosed] = useState(false);
  const offline = useLink(server).state !== "online";
  const anyFile = useCan(server)("sessions.files");
  const typed = /^\/(\S*)$/.exec(value)?.[1];
  const commands = useCommands(server, session, value.startsWith("/")).data;
  const found = typed === undefined || closed || !commands ? undefined : matching(commands, typed);
  const chosen = found?.[Math.min(picked, found.length - 1)];
  const send = useAction(onSend);
  const stop = useAction(onInterrupt);
  const failure = send.error ?? stop.error ?? refused;
  const sending = images.some((image) => !image.id && !image.failure);
  // Un fichier en échec ne doit pas manquer au message sans qu'on le sache.
  const broken = images.some((image) => image.failure);
  // Validé pendant qu'une image monte : le message part dès qu'elle est arrivée.
  const held = useRef<{ later: boolean }>(undefined);
  const nothing = !value.trim() && images.length === 0;
  const recall = useRef(-1);
  const waiting = line.queue?.items.length ?? 0;
  const follows = line.queue !== undefined && (busy || waiting > 0 || limit !== undefined);

  const write = (next: string) => prepare(session, next);
  const savedPrompts = usePrompts(server).known;
  const [browsing, setBrowsing] = useState(false);
  const [keeping, setKeeping] = useState(false);
  // Refermée, la liste rend la main à la saisie, le curseur à la fin du brouillon.
  const back = () => {
    setBrowsing(false);
    requestAnimationFrame(() => {
      const element = field.current;
      element?.focus();
      element?.setSelectionRange(element.value.length, element.value.length);
    });
  };
  useLayoutEffect(() => {
    const element = field.current;
    if (!element) return;
    element.style.height = "0";
    element.style.height = `${Math.min(element.scrollHeight, TALLEST)}px`;
  }, [value]);
  useEffect(() => {
    if (active) claimFocus(field.current ?? undefined);
  }, [active, session]);

  const voice = useVoice(server);
  const [choosing, setChoosing] = useState(false);
  const caret = useRef<number>(undefined);
  const dictation = useDictation(server, (spoken) => {
    const [next, position] = insert(value, caret.current ?? value.length, spoken);
    caret.current = position;
    write(next);
  });
  const { state: speech, start, finish } = dictation;
  const speaking = speech.step !== "idle" && speech.step !== "failed";
  const dictate = () => {
    if (!voice || offline || speech.step === "asking" || speech.step === "writing") return;
    if (speech.step === "recording") finish();
    else if (!voice.voice) setChoosing(true);
    else {
      caret.current = field.current?.selectionEnd;
      void start();
    }
  };
  const shortcut = useRef(dictate);
  useEffect(() => {
    shortcut.current = dictate;
  });
  useEffect(() => {
    if (!active) return;
    const listen = () => shortcut.current();
    window.addEventListener("merja:dictate", listen);
    return () => window.removeEventListener("merja:dictate", listen);
  }, [active]);
  // Un micro ouvert dans un onglet caché ne se voit plus : ce qui est dit rejoint le brouillon.
  useEffect(() => {
    if (!active) finish();
  }, [active, finish]);
  const spoke = useRef(false);
  useLayoutEffect(() => {
    if (spoke.current && !speaking && active) {
      const at = caret.current ?? value.length;
      field.current?.focus();
      field.current?.setSelectionRange(at, at);
    }
    spoke.current = speaking;
  }, [speaking, active, value]);

  /** Un envoi manqué revient dans la saisie. */
  const deliver = (
    message: { text: string; images: Attachment[]; later: boolean },
    onSuccess?: () => void,
  ) =>
    send.mutate(message, {
      onSuccess,
      onError: () => {
        if (!drafts.get(session)) write(message.text);
        tray.restore(message.images);
      },
    });
  const submit = (message = value, later = false) => {
    const content = message.trim();
    if ((!content && images.length === 0) || offline || broken) return;
    held.current = sending ? { later } : undefined;
    if (sending) return;
    const command = commands?.find(({ name }) => content.split(/\s/)[0] === `/${name}`);
    write("");
    recall.current = -1;
    if (content) {
      past.set(session, [content, ...(past.get(session) ?? []).filter((old) => old !== content)]);
    }
    const attached = tray.take();
    // Un menu du terminal ne se traduit pas : on y va avec la commande.
    const next = command?.terminal && !later ? onTerminal : undefined;
    deliver({ text: content, images: attached, later }, next);
  };
  useEffect(() => {
    if (sending || !held.current) return;
    const { later } = held.current;
    held.current = undefined;
    // Une image refusée ne laisse pas partir le message sans elle.
    if (!refused && !broken) submit(value, later);
  });
  const edit = (item: Queued) => {
    write([item.text, value].filter((part) => part.trim()).join("\n\n"));
    tray.restore(tray.known(item.images, item.files));
    field.current?.focus();
  };
  const complete = (command: ChatCommand) => {
    if (command.argument_hint) write(`/${command.name} `);
    else submit(`/${command.name}`);
    field.current?.focus();
  };

  const press = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.nativeEvent.isComposing || event.keyCode === 229) return;
    const plain = !event.shiftKey && !event.metaKey && !event.ctrlKey && !event.altKey;
    if (found && plain) {
      const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
      if (step && found.length > 0) {
        event.preventDefault();
        setPicked((Math.min(picked, found.length - 1) + step + found.length) % found.length);
        return;
      }
      if ((event.key === "Tab" || event.key === "Enter") && chosen) {
        event.preventDefault();
        if (event.key === "Tab") write(`/${chosen.name} `);
        else complete(chosen);
        return;
      }
      if (event.key === "Escape") {
        event.preventDefault();
        setClosed(true);
        return;
      }
    }
    if (event.key === "Enter" && !event.shiftKey && !event.altKey) {
      event.preventDefault();
      submit(value, follows && (event.metaKey || event.ctrlKey));
    } else if (event.key === "Escape" && busy) {
      event.preventDefault();
      stop.mutate(undefined);
    } else if ((event.key === "ArrowUp" || event.key === "ArrowDown") && plain) {
      const history = past.get(session) ?? [];
      const browsing = recall.current >= 0;
      if (!browsing && (value !== "" || event.key === "ArrowDown")) return;
      const next = recall.current + (event.key === "ArrowUp" ? 1 : -1);
      if (next >= history.length) return;
      event.preventDefault();
      recall.current = Math.max(-1, next);
      write(history[next] ?? "");
    }
  };

  const list = `commands-${session}`;
  return (
    <>
      {found && (
        <ul id={list} className={css.commands} role="listbox" aria-label={text.commands}>
          {found.map((command) => (
            <li
              key={command.name}
              id={`${list}-${command.name}`}
              role="option"
              aria-selected={command === chosen}
              ref={(row) => {
                if (command === chosen) row?.scrollIntoView({ block: "nearest" });
              }}
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => complete(command)}
            >
              <span>
                /{command.name}
                {command.argument_hint && <em> {command.argument_hint}</em>}
              </span>
              <small dir="auto">{command.description}</small>
              {command.terminal && <small>{text.inTerminal}</small>}
            </li>
          ))}
          {found.length === 0 && <li className={css.faint}>{text.noCommand}</li>}
        </ul>
      )}
      {browsing && (
        <PromptPicker
          server={server}
          folders={folders}
          draft={value}
          onPick={(prompt) => {
            write(added(value, prompt.text));
            back();
          }}
          onSave={() => {
            back();
            setKeeping(true);
          }}
          onClose={back}
        />
      )}
      {above}
      <Waits waits={waits} />
      <Waiting
        line={line}
        tool={tool}
        onEdit={edit}
        onSend={(item) =>
          deliver({
            text: item.text,
            images: tray.known(item.images, item.files),
            later: false,
          })
        }
      />
      {limit && <Comeback line={line} until={limit.until} onContinue={onContinue} />}
      {failure && <FailureNotice failure={failure} />}
      {speech.step === "failed" && (
        <FailureNotice
          failure={speech.failure}
          action={
            <>
              {speech.audio && (
                <Button onClick={() => dictation.retry(speech.audio ?? "")}>{t.voice.retry}</Button>
              )}
              <Button variant="plain" onClick={dictation.cancel}>
                {t.voice.dismiss}
              </Button>
            </>
          }
        />
      )}
      {offline && value && <p className={css.faint}>{text.offline}</p>}
      {images.length > 0 && (
        <ul className={css.tray} aria-label={anyFile ? text.files : text.images}>
          {images.map(({ key, thumb, id, file, failure }, index) => {
            const remove = (
              <button
                type="button"
                aria-label={file ? text.removeFile(file.name) : text.removeImage(index + 1)}
                onClick={() => {
                  held.current = undefined;
                  tray.remove(key);
                  field.current?.focus();
                }}
              >
                <X size={11} weight="bold" aria-hidden="true" />
              </button>
            );
            if (file) {
              const why = failure && t.failure(failure.code);
              // Un agent plus ancien ne dit rien du texte : rien ne s'affiche.
              const read =
                file.text === "extracted"
                  ? text.extracted
                  : file.text === "missing"
                    ? text.scanned
                    : undefined;
              return (
                <li key={key} className={css.file} data-failed={failure ? true : undefined}>
                  <span>
                    <strong title={file.name}>{file.name}</strong>
                    <small role={why ? "alert" : "status"} title={why?.fix}>
                      {why ? why.what : !id ? text.sending : ""}
                      {!why && file.size !== undefined && ` ${weight(file.size)}`}
                      {read && <span> {read}</span>}
                    </small>
                  </span>
                  {!id && !failure && <Spinner />}
                  {remove}
                </li>
              );
            }
            return (
              <li key={key} data-sending={!id || undefined}>
                {thumb ? (
                  <img src={thumb} alt={text.image(index + 1)} />
                ) : (
                  <ImageSquare size={26} role="img" aria-label={text.image(index + 1)} />
                )}
                {!id && <Spinner />}
                {remove}
              </li>
            );
          })}
        </ul>
      )}
      <div className={css.write} data-speaking={speaking || undefined}>
        <input
          ref={picker}
          type="file"
          accept={anyFile ? undefined : "image/*"}
          multiple
          hidden
          onChange={(event) => {
            void tray.add([...(event.target.files ?? [])], anyFile);
            event.target.value = "";
            field.current?.focus();
          }}
        />
        {!speaking && (
          <IconButton
            label={anyFile ? text.attachFile : text.attach}
            side="top"
            onClick={() => picker.current?.click()}
          >
            <Paperclip size={17} />
          </IconButton>
        )}
        <textarea
          ref={field}
          rows={1}
          hidden={speaking && !value}
          readOnly={speaking}
          aria-label={text.label(tool)}
          placeholder={text.placeholder(tool)}
          value={value}
          role={found ? "combobox" : undefined}
          aria-expanded={found ? true : undefined}
          aria-controls={found ? list : undefined}
          aria-activedescendant={found && chosen ? `${list}-${chosen.name}` : undefined}
          onChange={(event) => {
            recall.current = -1;
            setPicked(0);
            setClosed(false);
            held.current = undefined;
            write(event.target.value);
          }}
          onKeyDown={press}
          onPaste={(event) => {
            const files = dropped(event.clipboardData, anyFile);
            if (files.length === 0) return;
            event.preventDefault();
            void tray.add(files, anyFile);
          }}
        />
        {speaking && <VoiceBar state={speech} onFinish={finish} onCancel={dictation.cancel} />}
        {!speaking && savedPrompts && (
          <IconButton
            label={t.prompts.title}
            side="top"
            aria-expanded={browsing}
            onClick={() => (browsing ? back() : setBrowsing(true))}
          >
            <BookmarkSimple size={17} />
          </IconButton>
        )}
        {!speaking && voice && (
          <IconButton
            label={t.voice.dictate}
            combo="mod+d"
            side="top"
            disabled={offline}
            onClick={dictate}
          >
            <Microphone size={17} />
          </IconButton>
        )}
        {!speaking && follows && !nothing && (
          <IconButton
            label={t.chat.queue.add}
            combo="mod+enter"
            side="top"
            disabled={sending || offline}
            onClick={() => submit(value, true)}
          >
            <ListPlus size={18} />
          </IconButton>
        )}
        {speaking ? null : busy && nothing ? (
          <IconButton
            label={text.stop}
            combo={stopKey ? "esc" : undefined}
            side="top"
            variant="primary"
            busy={stop.isPending}
            onClick={() => stop.mutate(undefined)}
          >
            <Stop size={14} weight="fill" />
          </IconButton>
        ) : (
          <IconButton
            label={text.send}
            combo="enter"
            side="top"
            variant="primary"
            busy={sending}
            disabled={nothing || offline || broken}
            onClick={() => submit()}
          >
            <ArrowUp size={16} weight="bold" />
          </IconButton>
        )}
      </div>
      {keeping && (
        <PromptDialog
          server={server}
          draft={value}
          folders={folders}
          onClose={() => setKeeping(false)}
        />
      )}
      {voice && (
        <VoiceDialog
          server={server}
          voice={voice.voice ?? null}
          open={choosing}
          onClose={() => setChoosing(false)}
        />
      )}
    </>
  );
}
