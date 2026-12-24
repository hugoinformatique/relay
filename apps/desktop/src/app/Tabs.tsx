import { X } from "@phosphor-icons/react";
import { useEffect, useRef, type KeyboardEvent } from "react";
import { KindIcon } from "@/features/tools/icons";
import type { Project, Session } from "@/lib/api";
import { t } from "@/lib/text";
import { Drop } from "@/ui/Water";
import { labelOf, projectOf } from "./layout";
import css from "./shell.module.css";

const text = t.shell.session;

export function Tabs({
  sessions,
  projects,
  current,
  onSelect,
  onClose,
}: {
  sessions: Session[];
  projects: Project[];
  current: string | undefined;
  onSelect: (id: string) => void;
  onClose: (id: string) => void;
}) {
  const list = useRef<HTMLDivElement>(null);
  const reachable = current ?? sessions[0]?.id;
  const move = (event: KeyboardEvent) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
    if (!step) return;
    const tabs = [...(list.current?.querySelectorAll<HTMLElement>("[role=tab]") ?? [])];
    const at = tabs.indexOf(document.activeElement as HTMLElement);
    if (at < 0) return;
    event.preventDefault();
    tabs[(at + step + tabs.length) % tabs.length]?.focus();
  };
  const count = sessions.length;
  useEffect(() => {
    list.current
      ?.querySelector("[data-selected]")
      ?.scrollIntoView({ inline: "nearest", block: "nearest" });
  }, [current, count]);
  if (!count) return null;
  return (
    <div className={`glass ${css.tabs}`}>
      <div
        ref={list}
        className={css.track}
        role="tablist"
        aria-label={text.tabs}
        onKeyDown={move}
        data-tauri-drag-region
      >
        <Drop selector="[data-selected]" />
        {sessions.map((session) => {
          const project = projectOf(session.cwd, projects);
          return (
            <div
              key={session.id}
              className={css.tab}
              role="presentation"
              data-selected={session.id === current || undefined}
              onAuxClick={(event) => event.button === 1 && onClose(session.id)}
            >
              <button
                type="button"
                role="tab"
                aria-selected={session.id === current}
                tabIndex={session.id === reachable ? 0 : -1}
                onClick={() => onSelect(session.id)}
                onKeyDown={(event) => event.key === "Delete" && onClose(session.id)}
              >
                <KindIcon of={session} size={15} />
                <span className={css.name}>
                  {labelOf(session)}
                  {project && <small>{project.name}</small>}
                </span>
              </button>
              <button
                type="button"
                className={css.close}
                tabIndex={-1}
                aria-label={text.closeTab(labelOf(session))}
                onClick={() => onClose(session.id)}
              >
                <X size={12} weight="bold" aria-hidden="true" />
              </button>
            </div>
          );
        })}
      </div>
    </div>
  );
}
