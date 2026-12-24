import { Check, X } from "@phosphor-icons/react";
import { useNow } from "@/features/chat/Work";
import type { Schemas } from "@/lib/api";
import { lasting } from "@/lib/format";
import { t } from "@/lib/text";
import { Pulse } from "@/ui/Water";
import css from "./agents.module.css";

type SessionAgent = Schemas["SessionAgent"];

const text = t.chat;
const SHOWN = 6;

/** Ceux qui travaillent d'abord, puis les derniers finis, chacun à sa place dans le temps. */
export function pick(agents: SessionAgent[], limit = SHOWN): SessionAgent[] {
  if (agents.length <= limit) return agents;
  const rank = (agent: SessionAgent) => (agent.state === "running" ? 0 : 1);
  const kept = agents
    .map((agent, index) => ({ agent, index }))
    .sort((a, b) => rank(a.agent) - rank(b.agent) || b.index - a.index)
    // La dernière ligne sert à dire combien manquent.
    .slice(0, limit - 1);
  return kept.sort((a, b) => a.index - b.index).map(({ agent }) => agent);
}

/** Les sous-agents d'une session, chacun au bout de sa branche. */
export function Agents({
  agents,
  reading,
  onOpen,
}: {
  agents: SessionAgent[];
  /** Sous-agent dont la conversation est à l'écran. */
  reading: string | undefined;
  onOpen: (agent: string | undefined) => void;
}) {
  const now = useNow(agents.some((agent) => agent.state === "running"));
  if (agents.length === 0) return null;
  const shown = pick(agents);
  const rest = agents.length - shown.length;
  return (
    <ul className={css.agents} aria-label={text.agents.title}>
      {shown.map((agent, index) => {
        const running = agent.state === "running";
        const name = agent.title ?? agent.kind ?? text.agents.unnamed;
        const end = running ? now : agent.ended_at_ms;
        const spent =
          agent.started_at_ms && end ? lasting(Math.max(0, end - agent.started_at_ms)) : "";
        return (
          <li key={agent.id}>
            <Bough last={index === shown.length - 1 && rest === 0} flowing={running} />
            <button
              type="button"
              aria-current={agent.id === reading || undefined}
              title={name}
              onClick={() => onOpen(agent.id)}
            >
              <span className={css.bud} data-state={agent.state} aria-hidden="true">
                {running ? (
                  <Pulse size={13} />
                ) : agent.state === "done" ? (
                  <Check size={11} weight="bold" />
                ) : (
                  <X size={11} weight="bold" />
                )}
              </span>
              <span className={css.name}>
                {name}
                <span className="visually-hidden">, {text.states[agent.state]}</span>
              </span>
              <span className={css.time}>{spent}</span>
            </button>
          </li>
        );
      })}
      {rest > 0 && (
        <li>
          <Bough last flowing={false} />
          <button type="button" onClick={() => onOpen(undefined)}>
            <span className={css.name}>{text.agents.others(rest)}</span>
          </button>
        </li>
      )}
    </ul>
  );
}

/** La branche qui part de la session et tourne vers son sous-agent. L'eau y coule tant qu'il travaille. */
function Bough({ last, flowing }: { last: boolean; flowing: boolean }) {
  const elbow = "M1 0V5C1 11 4 14 10 14H16";
  return (
    <svg className={css.bough} width="17" height="28" viewBox="0 0 17 28" aria-hidden="true">
      {!last && <path d="M1 0V28" />}
      <path d={elbow} />
      {flowing && <path className={css.flow} d={elbow} pathLength={1} />}
    </svg>
  );
}
