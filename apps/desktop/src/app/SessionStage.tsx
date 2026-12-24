import { useCallback, useEffect, useRef, useState } from "react";
import { ChatView } from "@/features/chat/ChatView";
import { TerminalView } from "@/features/terminal/TerminalView";
import { KindIcon } from "@/features/tools/icons";
import type { Session } from "@/lib/api";
import { t } from "@/lib/text";
import { lastPress } from "@/lib/press";
import { pourInto } from "@/ui";
import { isStill, type Box } from "@/ui/liquid";
import { boxOfElement, pour, Waking } from "@/ui/Water";
import type { Mode } from "./layout";
import css from "./shell.module.css";

/** Le temps de voir la goutte se former, sans faire attendre une session déjà prête. */
const SEEN = 700;
const WATER = "var(--water-deep)";
const GLASS = "var(--poured)";
const BODY = 46;

/** Le corps de la goutte qui respire au centre. */
const heart = (): Box | undefined => {
  const box = boxOfElement(document.querySelector("[data-waking]"));
  return (
    box && {
      x: box.x + box.width / 2 - BODY,
      y: box.y + box.height / 2 - BODY,
      width: 2 * BODY,
      height: 2 * BODY,
    }
  );
};

/** Une session se lance : la fenêtre qu'on vient de valider, ou le choix du menu, devient sa goutte. */
export function gather(fromDialog: boolean) {
  const goal = { to: heart, tint: [GLASS, WATER] as const };
  const press = lastPress();
  if (fromDialog) pourInto(goal);
  else if (press) pour({ from: press.box, radius: BODY, ...goal });
}

/** La goutte devient la zone de saisie, ou s'ouvre en grand sur le terminal. */
function release(content: HTMLElement) {
  if (isStill()) return;
  const from = heart();
  const pool = content.querySelector<HTMLElement>("[data-pool]");
  if (from && pool?.checkVisibility({ visibilityProperty: true })) {
    pool.dataset.poured = "coming";
    pour({
      from,
      to: () => boxOfElement(pool),
      radius: 28,
      tint: [WATER, GLASS],
      onEnd: () => delete pool.dataset.poured,
    });
    content.animate({ opacity: [0, 1] }, { duration: 320, easing: "ease" });
    return;
  }
  content.animate(
    { clipPath: ["circle(46px at 50% 50%)", "circle(75% at 50% 50%)"], opacity: [0, 1, 1] },
    { duration: 480, easing: "cubic-bezier(0.32, 0.72, 0, 1)" },
  );
}

/**
 * Une session ouverte, en chat ou en terminal. Le terminal n'est ouvert que si on le demande, puis
 * reste branché : passer de l'un à l'autre est immédiat.
 */
export function SessionStage({
  server,
  session,
  project,
  active,
  mode,
  waking,
  agent,
  onAgent,
  onAwake,
  onMode,
  onReopen,
  onClose,
  onSettings,
}: {
  server: string;
  session: Session;
  project: string | undefined;
  active: boolean;
  mode: Mode;
  /** Vient d'être lancée ici. */
  waking: boolean;
  /** Sous-agent dont on lit la conversation, dans le chat. */
  agent: string | undefined;
  onAgent: (agent: string | undefined) => void;
  onAwake: () => void;
  onMode: (mode: Mode) => void;
  onReopen: () => void;
  onClose: () => void;
  onSettings: () => void;
}) {
  const [opened, setOpened] = useState({ chat: mode === "chat", terminal: mode === "terminal" });
  if (!opened[mode]) setOpened({ ...opened, [mode]: true });

  const content = useRef<HTMLDivElement>(null);
  const [asleep, setAsleep] = useState(waking);
  const born = useRef(0);
  useEffect(() => {
    born.current = performance.now();
  }, []);
  const ready = useCallback(() => {
    if (!asleep) return;
    const rest = Math.max(0, SEEN - (performance.now() - born.current));
    setTimeout(() => {
      setAsleep(false);
      onAwake();
      if (content.current) release(content.current);
    }, rest);
  }, [asleep, onAwake]);

  return (
    <>
      <div ref={content} className={css.content} style={asleep ? { opacity: 0 } : undefined}>
        {opened.terminal && (
          <div className={css.view} hidden={mode !== "terminal"}>
            <TerminalView
              server={server}
              session={session.id}
              active={active && mode === "terminal"}
              multiline={session.kind !== "shell"}
              onReady={mode === "terminal" ? ready : undefined}
              onReopen={onReopen}
              onClose={onClose}
            />
          </div>
        )}
        {opened.chat && (
          <div className={css.view} hidden={mode !== "chat"}>
            <ChatView
              server={server}
              session={session}
              active={active && mode === "chat"}
              onReady={mode === "chat" ? ready : undefined}
              agent={agent}
              onAgent={onAgent}
              onTerminal={() => onMode("terminal")}
              onReopen={onReopen}
              onSettings={onSettings}
            />
          </div>
        )}
      </div>
      {waking && (
        <div className={css.awaken} data-done={asleep ? undefined : mode}>
          <Waking
            icon={<KindIcon of={session} size={30} />}
            label={t.shell.session.waking(
              session.kind === "assistant" ? session.name : t.shell.session.kinds[session.kind],
              project,
            )}
          />
        </div>
      )}
    </>
  );
}
