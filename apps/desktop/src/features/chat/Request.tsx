import { Check } from "@phosphor-icons/react";
import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import type { ChatAgent, ChatReply, ChatRequest, Schemas } from "@/lib/api";
import { cameByKey } from "@/lib/press";
import { useAction } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, FailureNotice } from "@/ui";
import { Drop } from "@/ui/Water";
import css from "./chat.module.css";
import { Diff } from "./Diff";
import { Code, Markdown } from "./MarkdownView";

const text = t.chat.request;

type Question = Schemas["ChatQuestion"];
type ApprovalChoice = Schemas["ApprovalChoice"];

/** Une demande vient d'apparaître : une frappe déjà partie ne doit pas y répondre. */
const GUARD = 450;

const typing = (target: EventTarget) =>
  target instanceof HTMLTextAreaElement || target instanceof HTMLInputElement;

export function Request({
  request,
  tool,
  position,
  agents,
  onReply,
  since = 0,
}: {
  request: ChatRequest;
  tool: string;
  position: string | undefined;
  agents: ChatAgent[];
  onReply: (reply: ChatReply) => Promise<void>;
  /** Quand la page est revenue à l'écran : la garde repart de là. */
  since?: number;
}) {
  const box = useRef<HTMLDivElement>(null);
  const born = useRef(0);
  const title = useId();
  const send = useAction(onReply);
  const agent = agents.find(({ id }) => id === request.agent_id);
  useEffect(() => {
    born.current = performance.now();
    // La saisie laisse sa place à la demande : le clavier la suit.
    if (document.activeElement === document.body || typing(document.activeElement ?? document)) {
      box.current?.querySelector<HTMLElement>("[data-answers]")?.focus({ preventScroll: true });
    }
  }, []);
  const { content } = request;
  const reply = (value: ChatReply) => {
    if (!send.isPending) send.mutate(value);
  };
  const early = () => performance.now() - Math.max(born.current, since) < GUARD;
  const heading = (label: string) => (
    <header>
      <h3 id={title}>{label}</h3>
      {position && <span>{position}</span>}
    </header>
  );
  return (
    <div ref={box} className={css.request} role="group" aria-labelledby={title} aria-live="polite">
      {content.type === "questions" ? (
        <Questions
          questions={content.questions}
          title={title}
          position={position}
          busy={send.isPending}
          early={early}
          onReply={reply}
        />
      ) : content.type === "plan" ? (
        <Choices
          labels={text.planEffects}
          choices={content.choices}
          busy={send.isPending}
          early={early}
          onReply={reply}
        >
          {heading(text.planTitle)}
          <div className={css.plan} tabIndex={0}>
            <Markdown>{content.plan}</Markdown>
          </div>
        </Choices>
      ) : content.type === "folder" ? (
        <Choices
          labels={text.folderEffects}
          choices={content.choices}
          busy={send.isPending}
          early={early}
          direct
          onReply={reply}
        >
          {heading(text.folderTitle)}
          <Code language="">{content.path}</Code>
          <p>{text.folderBody(tool)}</p>
        </Choices>
      ) : (
        <Choices
          labels={text.effects}
          choices={content.choices}
          busy={send.isPending}
          early={early}
          onReply={reply}
        >
          {heading(text.approve[content.tool.action])}
          {(content.reason ?? content.tool.title) && <p>{content.reason ?? content.tool.title}</p>}
          {agent && <p>{text.from(agent.title ?? agent.kind ?? t.chat.agents.unnamed)}</p>}
          {content.tool.files.length > 0
            ? content.tool.files.map((file) => <Diff key={file.path} file={file} />)
            : content.tool.subject && (
                <Code language={content.tool.action === "command" ? "bash" : ""}>
                  {content.tool.subject}
                </Code>
              )}
        </Choices>
      )}
      {send.error && <FailureNotice failure={send.error} />}
    </div>
  );
}

function Choices({
  labels,
  choices,
  busy,
  early,
  direct = false,
  onReply,
  children,
}: {
  labels: Record<ApprovalChoice["effect"], string>;
  choices: ApprovalChoice[];
  busy: boolean;
  early: () => boolean;
  /** Refuser ne s'accompagne d'aucune consigne : l'outil se ferme. */
  direct?: boolean;
  onReply: (reply: ChatReply) => void;
  children: ReactNode;
}) {
  const [refusing, setRefusing] = useState(false);
  const [message, setMessage] = useState("");
  const [keys, setKeys] = useState(cameByKey);
  const deny = choices.find((choice) => choice.effect === "deny");
  const pick = (choice: ApprovalChoice) => {
    // Refuser peut s'accompagner d'une consigne : c'est ce que propose aussi le terminal.
    if (choice.effect === "deny" && !refusing && !direct) setRefusing(true);
    else onReply({ type: "choice", id: choice.id, message: message.trim() || null });
  };
  const press = (event: KeyboardEvent) => {
    setKeys(true);
    if (event.key === "Escape") {
      event.preventDefault();
      if (deny && !early() && !direct) setRefusing(!refusing);
      return;
    }
    if (typing(event.target) || event.metaKey || event.ctrlKey || event.altKey || early()) return;
    const choice = choices[Number(event.key) - 1];
    if (!choice) return;
    event.preventDefault();
    pick(choice);
  };
  // L'accord simple est l'action mise en avant, à droite ; le refus la précède.
  const main = choices.find(({ effect }) => effect !== "deny");
  const wider = choices.filter((choice) => choice !== main && choice !== deny);
  const button = (choice: ApprovalChoice, variant: "primary" | "quiet") => (
    <Button
      key={choice.id}
      variant={variant}
      busy={busy}
      title={choice.scope ? text.scope(choice.scope) : undefined}
      onClick={() => pick(choice)}
    >
      <span className={css.key} aria-hidden="true">
        {choices.indexOf(choice) + 1}
      </span>
      {labels[choice.effect]}
    </Button>
  );
  return (
    <div
      className={css.choices}
      data-answers
      data-keys={keys || undefined}
      tabIndex={-1}
      onKeyDown={press}
    >
      <div className={css.asked}>{children}</div>
      {refusing && deny ? (
        <form
          className={css.refusal}
          onSubmit={(event) => {
            event.preventDefault();
            pick(deny);
          }}
        >
          <input
            autoFocus
            aria-label={text.instead}
            placeholder={text.instead}
            value={message}
            onChange={(event) => setMessage(event.target.value)}
          />
          <Button variant="danger" type="submit" busy={busy}>
            {labels.deny}
          </Button>
        </form>
      ) : (
        <footer>
          {wider.length > 0 && <div>{wider.map((choice) => button(choice, "quiet"))}</div>}
          {deny && button(deny, "quiet")}
          {main && button(main, "primary")}
        </footer>
      )}
    </div>
  );
}

interface Draft {
  picked: string[];
  other: string;
  /** La réponse libre est retenue. */
  free: boolean;
}

const EMPTY: Draft = { picked: [], other: "", free: false };

export const answersOf = ({ picked, other, free }: Draft) => [
  ...picked,
  ...(free && other.trim() ? [other.trim()] : []),
];

function Questions({
  questions,
  title,
  position,
  busy,
  early,
  onReply,
}: {
  questions: Question[];
  title: string;
  position: string | undefined;
  busy: boolean;
  early: () => boolean;
  onReply: (reply: ChatReply) => void;
}) {
  const [at, setAt] = useState(0);
  const [drafts, setDrafts] = useState<Record<string, Draft>>({});
  const list = useRef<HTMLDivElement>(null);
  const question = questions[at];
  if (!question) return null;
  const draft = drafts[question.id] ?? EMPTY;
  const last = at === questions.length - 1;
  const change = (next: Partial<Draft>) =>
    setDrafts((known) => ({ ...known, [question.id]: { ...draft, ...next } }));
  const complete = (draft: Draft | undefined) => answersOf(draft ?? EMPTY).length > 0;
  const go = (index: number) => {
    setAt(index);
    requestAnimationFrame(() => list.current?.focus({ preventScroll: true }));
  };
  const forward = () => {
    if (!complete(draft)) return;
    if (!last) {
      go(at + 1);
      return;
    }
    const missing = questions.findIndex(({ id }) => !complete(drafts[id]) && id !== question.id);
    if (missing >= 0) {
      go(missing);
      return;
    }
    onReply({
      type: "answers",
      answers: Object.fromEntries(
        questions.map(({ id }) => [
          id,
          answersOf(id === question.id ? draft : (drafts[id] ?? EMPTY)),
        ]),
      ),
    });
  };
  const toggle = (label: string) => {
    if (question.multiple) {
      const picked = draft.picked.includes(label)
        ? draft.picked.filter((other) => other !== label)
        : [...draft.picked, label];
      change({ picked });
    } else change({ picked: [label], free: false });
  };
  const focus = (index: number) => {
    const rows = list.current?.querySelectorAll<HTMLElement>("[data-option]") ?? [];
    rows[(index + rows.length) % rows.length]?.focus();
  };
  const press = (event: KeyboardEvent) => {
    const inside = typing(event.target);
    if (event.key === "Escape") {
      event.preventDefault();
      if (!early()) onReply({ type: "dismiss" });
    } else if (event.key === "Enter") {
      // Sur un choix, Entrée le retient ; une seconde fois, elle passe à la suite.
      const row = (event.target as HTMLElement).closest<HTMLElement>("[data-option]");
      event.preventDefault();
      if (early()) return;
      if (!inside && row?.getAttribute("aria-checked") === "false") row.click();
      else forward();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      const rows = [...(list.current?.querySelectorAll("[data-option]") ?? [])];
      event.preventDefault();
      const now = rows.findIndex((row) => row.contains(event.target as Node));
      focus(event.key === "ArrowDown" ? now + 1 : now < 0 ? -1 : now - 1);
    } else if (!inside && !early() && !event.metaKey && !event.ctrlKey && !event.altKey) {
      const index = Number(event.key) - 1;
      const option = question.options[index];
      if (!option) return;
      event.preventDefault();
      focus(index);
      toggle(option.label);
    }
  };
  const previewed =
    question.options.find((option) => draft.picked.includes(option.label) && option.preview) ??
    question.options.find((option) => option.preview);
  return (
    <div className={css.questions} data-answers tabIndex={-1} onKeyDown={press}>
      <header>
        <h3 id={title}>{question.question}</h3>
        {questions.length > 1 ? (
          <span>{text.position(at + 1, questions.length)}</span>
        ) : (
          position && <span>{position}</span>
        )}
      </header>
      {question.multiple && <p>{text.several}</p>}
      <div className={css.asked} data-preview={previewed ? true : undefined}>
        <div
          ref={list}
          className={css.options}
          role={question.multiple ? "group" : "radiogroup"}
          aria-labelledby={title}
          tabIndex={-1}
        >
          {!question.multiple && <Drop selector="[aria-checked=true]" radius={21} />}
          {question.options.map((option, index) => {
            const checked = draft.picked.includes(option.label);
            return (
              <button
                key={option.label}
                type="button"
                data-option
                role={question.multiple ? "checkbox" : "radio"}
                aria-checked={checked}
                className={css.option}
                onClick={() => toggle(option.label)}
              >
                <span className={css.mark} aria-hidden="true">
                  {checked ? <Check size={12} weight="bold" /> : index + 1}
                </span>
                <span>
                  {option.label}
                  {option.description && <small>{option.description}</small>}
                </span>
              </button>
            );
          })}
          {question.free_text && (
            <div
              className={css.option}
              data-option
              data-free
              tabIndex={-1}
              aria-checked={draft.free && draft.other.trim() !== ""}
              onFocus={(event) =>
                event.target === event.currentTarget &&
                event.currentTarget.querySelector("input")?.focus()
              }
            >
              <span className={css.mark} aria-hidden="true">
                {draft.free && draft.other.trim() ? (
                  <Check size={12} weight="bold" />
                ) : (
                  question.options.length + 1
                )}
              </span>
              <input
                type={question.secret ? "password" : "text"}
                autoComplete="off"
                aria-label={question.options.length > 0 ? text.other : question.question}
                placeholder={question.options.length > 0 ? text.otherHint : undefined}
                value={draft.other}
                onChange={(event) =>
                  change({
                    other: event.target.value,
                    free: event.target.value.trim() !== "",
                    ...(!question.multiple && event.target.value.trim() && { picked: [] }),
                  })
                }
              />
            </div>
          )}
        </div>
        {previewed?.preview && (
          <div className={css.preview} tabIndex={0}>
            <Markdown>{previewed.preview}</Markdown>
          </div>
        )}
      </div>
      <footer>
        <div>
          <Button variant="plain" onClick={() => onReply({ type: "dismiss" })}>
            {text.skip}
          </Button>
        </div>
        {at > 0 && <Button onClick={() => go(at - 1)}>{text.previous}</Button>}
        <Button variant="primary" busy={busy} disabled={!complete(draft)} onClick={forward}>
          {last ? text.submit : text.next}
        </Button>
      </footer>
    </div>
  );
}
