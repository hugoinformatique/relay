import { ArrowBendDownRight, Prohibit, Scissors, WarningCircle } from "@phosphor-icons/react";
import { memo, useMemo } from "react";
import type { Chat, ChatItem } from "@/lib/api";
import { t } from "@/lib/text";
import { Pulse } from "@/ui/Water";
import css from "./chat.module.css";
import type { Outgoing } from "./data";
import { Markdown } from "./MarkdownView";
import { group } from "./turns";
import { useNow, Work } from "./Work";
import { lasting } from "@/lib/format";

const text = t.chat;

const NOTICES = {
  command: undefined,
  output: ArrowBendDownRight,
  compacted: Scissors,
  interrupted: Prohibit,
  error: WarningCircle,
} as const;

const Entry = memo(function Entry({ item: { content } }: { item: ChatItem }) {
  if (content.type === "user") {
    return (
      <div className={css.mine} data-selectable>
        <span className="visually-hidden">{text.you} : </span>
        {content.text}
        {content.images > 0 && <small>{text.images(content.images)}</small>}
      </div>
    );
  }
  if (content.type === "assistant") return <Markdown>{content.text}</Markdown>;
  if (content.type !== "notice") return null;
  if (content.kind === "command") {
    return (
      <div className={css.mine}>
        <code>{content.text}</code>
      </div>
    );
  }
  const Icon = NOTICES[content.kind];
  const long = content.kind === "output" || content.kind === "error";
  return (
    <div className={css.notice} data-kind={content.kind}>
      {Icon && <Icon size={15} aria-hidden="true" />}
      {long && content.text ? (
        <pre data-selectable>{content.text}</pre>
      ) : (
        <span>{content.text ?? text.notices[content.kind]}</span>
      )}
    </div>
  );
});

function Working({ tool, since }: { tool: string; since: number | undefined }) {
  const now = useNow(true);
  const time = since === undefined ? 0 : now - since;
  return (
    <div className={css.working} role="status">
      <Pulse size={22} />
      <span>{text.working(tool)}</span>
      {time >= 3000 && <span className={css.aside}>{lasting(time)}</span>}
    </div>
  );
}

export function Thread({
  chat,
  tool,
  outgoing = [],
  onAgent,
}: {
  chat: Chat;
  tool: string;
  outgoing?: Outgoing[];
  onAgent: (id: string) => void;
}) {
  const { items, busy, agents, requests } = chat;
  const blocks = useMemo(() => group(items), [items]);
  const since = items.findLast(({ content }) => content.type === "user")?.at_ms ?? undefined;
  return (
    <>
      {blocks.map((block, index) =>
        block.kind === "item" ? (
          <Entry key={block.key} item={block.item} />
        ) : (
          <Work
            key={block.key}
            steps={block.steps}
            live={busy && index === blocks.length - 1}
            agents={agents}
            onAgent={onAgent}
          />
        ),
      )}
      {outgoing.map((message) => (
        <div key={message.id} className={css.mine} data-pending>
          {message.images.length > 0 && (
            <span className={css.pictures}>
              {message.images.map(({ key, thumb }) => (
                <img key={key} src={thumb} alt="" hidden={!thumb} />
              ))}
            </span>
          )}
          {message.text}
          {busy && <small>{text.waiting}</small>}
        </div>
      ))}
      {busy && requests.length === 0 && <Working tool={tool} since={since} />}
    </>
  );
}
