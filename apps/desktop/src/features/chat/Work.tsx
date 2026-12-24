import {
  Brain,
  Check,
  CaretRight,
  FileText,
  Globe,
  ListChecks,
  MagnifyingGlass,
  MapTrifold,
  PencilSimple,
  PlugsConnected,
  Question,
  Robot,
  Terminal,
  Wrench,
  type Icon,
} from "@phosphor-icons/react";
import { memo, useEffect, useId, useState, type ReactNode } from "react";
import type { ChatAgent, ChatItem, ChatTool } from "@/lib/api";
import { count, lasting } from "@/lib/format";
import { t } from "@/lib/text";
import { Pulse, Stream } from "@/ui/Water";
import css from "./chat.module.css";
import { Diff } from "./Diff";
import { Code, Markdown } from "./MarkdownView";
import { spent, toolsOf, touched } from "./turns";

const text = t.chat;

const ICONS: Record<ChatTool["action"], Icon> = {
  command: Terminal,
  read: FileText,
  edit: PencilSimple,
  search: MagnifyingGlass,
  web: Globe,
  agent: Robot,
  tasks: ListChecks,
  question: Question,
  plan: MapTrifold,
  mcp: PlugsConnected,
  other: Wrench,
};

const LIVE = 5;

/** `mcp__serveur__action` : le serveur puis l'action. */
const nameOf = (tool: ChatTool) =>
  tool.action === "mcp"
    ? tool.name
        .replace(/^mcp__/, "")
        .replace("__", ", ")
        .replaceAll("_", " ")
    : tool.action === "other"
      ? tool.name
      : text.actions[tool.action];

/** Seconde courante, tant que quelque chose est en cours. */
export function useNow(running: boolean): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    if (!running) return;
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [running]);
  return now;
}

/** La goutte d'une ligne, sur le courant. */
function Bead({ id, large, children }: { id: string; large?: boolean; children: ReactNode }) {
  return (
    <span className={css.bead} data-bead={id} data-large={large} aria-hidden="true">
      <span>{children}</span>
    </span>
  );
}

function Sums({ added, removed }: { added: number; removed: number }) {
  if (!added && !removed) return null;
  return (
    <span className={css.sums}>
      <span aria-hidden="true">
        {added > 0 && <ins>+{added}</ins>} {removed > 0 && <del>−{removed}</del>}
      </span>
      <span className="visually-hidden">{text.lines(added, removed)}</span>
    </span>
  );
}

function Detail({ tool }: { tool: ChatTool }) {
  return (
    <div className={css.detail}>
      {tool.action === "command" && tool.subject && <Code language="bash">{tool.subject}</Code>}
      {tool.files.map((file) => (
        <Diff key={file.path} file={file} />
      ))}
      {tool.tasks.length > 0 && <Tasks tool={tool} />}
      {tool.answers.map(({ question, answers }) => (
        <p key={question} className={css.answer}>
          <span>{question}</span>
          <strong>{answers.length > 0 ? answers.join(", ") : text.noAnswer}</strong>
        </p>
      ))}
      {tool.output &&
        (tool.action === "plan" || tool.action === "agent" ? (
          <Markdown>{tool.output}</Markdown>
        ) : (
          <pre className={css.output} tabIndex={0}>
            {tool.output}
          </pre>
        ))}
      {tool.output_truncated && <p className={css.faint}>{text.truncated}</p>}
    </div>
  );
}

function Tasks({ tool }: { tool: ChatTool }) {
  return (
    <ul className={css.tasks}>
      {tool.tasks.map((task, index) => (
        <li key={index} data-state={task.state}>
          <span className={css.task} aria-hidden="true">
            {task.state === "done" ? (
              <Check size={13} weight="bold" />
            ) : task.state === "active" ? (
              <Pulse size={16} />
            ) : (
              <i />
            )}
          </span>
          <span>
            {task.label}
            <span className="visually-hidden">, {text.taskStates[task.state]}</span>
          </span>
        </li>
      ))}
    </ul>
  );
}

const hasDetail = (tool: ChatTool) =>
  [tool.output ?? "", tool.files, tool.tasks, tool.answers].some(({ length }) => length > 0) ||
  (tool.action === "command" && Boolean(tool.title && tool.subject));

function Step({ item, open: initially = false }: { item: ChatItem; open?: boolean }) {
  const [chosen, setChosen] = useState<boolean>();
  const id = useId();
  const { content } = item;
  if (content.type === "reasoning") {
    const open = chosen ?? false;
    return (
      <li>
        <button
          type="button"
          className={css.step}
          aria-expanded={open}
          aria-controls={id}
          onClick={() => setChosen(!open)}
        >
          <Bead id={item.id}>
            <Brain size={14} />
          </Bead>
          <span className={css.what}>{text.reasoning}</span>
          {!open && <span className={css.subject}>{content.text.split("\n")[0]}</span>}
          <CaretRight size={11} weight="bold" className={css.caret} aria-hidden="true" />
        </button>
        {open && (
          <div id={id} className={css.detail}>
            <Markdown>{content.text}</Markdown>
          </div>
        )}
      </li>
    );
  }
  if (content.type !== "tool") return null;
  const tool = content;
  const Icon = ICONS[tool.action];
  const detailed = hasDetail(tool);
  const open = detailed && (chosen ?? initially);
  const sums = tool.files.reduce(
    (sum, file) => ({ added: sum.added + file.added, removed: sum.removed + file.removed }),
    { added: 0, removed: 0 },
  );
  const done = tool.tasks.filter((task) => task.state === "done").length;
  const line = (
    <>
      <Bead id={item.id}>
        {tool.state === "running" ? <Pulse size={16} /> : <Icon size={14} />}
      </Bead>
      <span className={css.what}>{tool.title ?? nameOf(tool)}</span>
      {tool.subject && <code className={css.subject}>{tool.subject}</code>}
      {tool.tasks.length > 0 && (
        <span className={css.aside}>{text.tasks(done, tool.tasks.length)}</span>
      )}
      <Sums {...sums} />
      {(tool.state === "failed" || tool.state === "denied" || tool.state === "stopped") && (
        <span className={css.aside} data-state={tool.state}>
          {text.states[tool.state]}
        </span>
      )}
      {tool.state === "running" && <span className="visually-hidden">{text.states.running}</span>}
      {tool.state === "done" && (tool.duration_ms ?? 0) >= 2000 && (
        <span className={css.aside}>{lasting(tool.duration_ms ?? 0)}</span>
      )}
    </>
  );
  return (
    <li>
      {detailed ? (
        <button
          type="button"
          className={css.step}
          aria-expanded={open}
          aria-controls={id}
          onClick={() => setChosen(!open)}
        >
          {line}
          <CaretRight size={11} weight="bold" className={css.caret} aria-hidden="true" />
        </button>
      ) : (
        <div className={css.step}>{line}</div>
      )}
      {open && (
        <div id={id}>
          <Detail tool={tool} />
        </div>
      )}
    </li>
  );
}

export const nameOfAgent = (agent: ChatAgent | undefined) =>
  agent?.title ?? agent?.kind ?? text.agents.unnamed;

/** Durée, consommation et issue d'un sous-agent. */
export function useAgentFacts(agent: ChatAgent | undefined): string {
  const running = agent?.state === "running";
  const now = useNow(running);
  if (!agent) return "";
  const end = running ? now : agent.ended_at_ms;
  return [
    !running && agent.state !== "done" ? text.states[agent.state] : undefined,
    agent.started_at_ms && end ? lasting(end - agent.started_at_ms) : undefined,
    agent.tokens &&
      text.agents.tokens(
        count(
          agent.tokens.input +
            agent.tokens.output +
            agent.tokens.cache_read +
            agent.tokens.cache_write,
        ),
      ),
  ]
    .filter(Boolean)
    .join(" · ");
}

/** Un sous-agent, avec ce qu'il fait en ce moment : une goutte plus grosse sur le même courant. */
export function Lane({
  agent,
  narrow = false,
  onOpen,
}: {
  agent: ChatAgent;
  /** Dans une bulle étroite, durée et consommation passent sous le nom. */
  narrow?: boolean;
  onOpen: (id: string) => void;
}) {
  const running = agent.state === "running";
  const name = nameOfAgent(agent);
  const facts = useAgentFacts(agent);
  return (
    <li>
      <button
        type="button"
        className={css.lane}
        data-running={running || undefined}
        aria-label={text.agents.open(name)}
        onClick={() => onOpen(agent.id)}
      >
        <Bead id={agent.id} large>
          {running ? <Pulse size={24} /> : <Robot size={18} />}
        </Bead>
        <span className={css.told}>
          <strong>{name}</strong>
          {running && agent.activity && <span>{agent.activity}</span>}
          {narrow && <small>{facts}</small>}
        </span>
        {!narrow && <small>{facts}</small>}
        <CaretRight size={11} weight="bold" className={css.caret} aria-hidden="true" />
      </button>
    </li>
  );
}

interface WorkProps {
  steps: ChatItem[];
  /** Dernier bloc d'une réponse en cours. */
  live: boolean;
  agents: ChatAgent[];
  onAgent: (id: string) => void;
}

export const Work = memo(
  function Work({ steps, live, agents, onAgent }: WorkProps) {
    const [chosen, setChosen] = useState<boolean>();
    const tools = toolsOf(steps);
    const lanes = tools.flatMap((tool) => agents.find((agent) => agent.id === tool.agent_id) ?? []);
    const plain = steps.filter(
      ({ content }) =>
        content.type !== "tool" || !lanes.some((agent) => agent.id === content.agent_id),
    );
    const open = chosen ?? live;
    const files = touched(tools);
    const failed = tools.filter((tool) => tool.state === "failed").length;
    const time = spent(steps);
    // Pendant le travail, seuls les derniers gestes restent à l'écran.
    const shown = live && chosen === undefined ? plain.slice(-LIVE) : plain;
    const alone = plain.length === 1;
    return (
      <div className={css.work}>
        <Stream />
        {!alone && plain.length > 0 && (
          <button
            type="button"
            className={css.summary}
            aria-expanded={open}
            onClick={() => setChosen(!open)}
          >
            <Bead id="summary">
              <CaretRight size={11} weight="bold" className={css.caret} />
            </Bead>
            <span>
              {[
                text.steps(plain.length),
                files.length > 0 && text.files(files.length),
                failed > 0 && text.failedSteps(failed),
                !live && time !== undefined && time >= 1000 && lasting(time),
              ]
                .filter(Boolean)
                .join(" · ")}
            </span>
          </button>
        )}
        {(open || alone) && plain.length > 0 && (
          <ul className={css.steps}>
            {shown.map((item) => (
              <Step
                key={item.id}
                item={item}
                open={live && item.content.type === "tool" && item.content.tasks.length > 0}
              />
            ))}
          </ul>
        )}
        {!open && !alone && files.length > 0 && (
          <ul className={css.touched}>
            {files.slice(0, 6).map((file) => (
              <li key={file.path} title={file.path}>
                <code>{file.path.slice(file.path.lastIndexOf("/") + 1)}</code>
                <Sums {...file} />
              </li>
            ))}
          </ul>
        )}
        {lanes.length > 0 && (
          <ul className={css.lanes}>
            {lanes.map((agent) => (
              <Lane key={agent.id} agent={agent} onOpen={onAgent} />
            ))}
          </ul>
        )}
      </div>
    );
  },
  (before, after) =>
    before.live === after.live &&
    before.onAgent === after.onAgent &&
    before.agents === after.agents &&
    before.steps.length === after.steps.length &&
    before.steps.every((step, index) => step === after.steps[index]),
);
