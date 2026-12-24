import { AppWindow, ArrowUpRight, BracketsCurly } from "@phosphor-icons/react";
import type { Port } from "@/lib/api";
import { t } from "@/lib/text";
import { Button, Spinner } from "@/ui";
import { placeOf, type Apps } from "./ports";
import css from "./ports.module.css";

const text = t.shell.ports;

const same = (left: Port | undefined, right: Port) =>
  left?.port === right.port && left.host === right.host;

function hint(port: Port): string {
  return port.page ? text.hint(port.program) : text.hintNoPage(port.program);
}

/** Une page, ou une app qui répond sans page d'accueil. */
export function PortIcon({ port }: { port: Port }) {
  const Icon = port.page ? AppWindow : BracketsCurly;
  return <Icon size={16} aria-hidden="true" />;
}

/** Le numéro du port : l'app s'ouvre dans le navigateur par défaut. */
export function PortButtons({ apps, list }: { apps: Apps; list: Port[] }) {
  if (list.length === 0) return null;
  return (
    <span className={css.buttons}>
      {list.map((port) => (
        <Button
          key={port.port}
          className={css.button}
          busy={same(apps.opening, port)}
          aria-label={text.open(placeOf(port), port.port)}
          title={hint(port)}
          onClick={() => apps.open(port)}
        >
          {port.port}
          <ArrowUpRight size={12} weight="bold" aria-hidden="true" />
        </Button>
      ))}
    </span>
  );
}

/** Une ligne par app ouverte : sa branche, puis son port. */
export function PortRows({
  apps,
  list,
  className = "",
}: {
  apps: Apps;
  list: Port[];
  className?: string;
}) {
  if (list.length === 0) return null;
  return (
    <ul className={`${css.rows} ${className}`} aria-label={text.label}>
      {list.map((port) => {
        const busy = same(apps.opening, port);
        return (
          <li key={port.port}>
            <button
              type="button"
              aria-label={text.open(placeOf(port), port.port)}
              aria-busy={busy || undefined}
              title={hint(port)}
              onClick={() => !busy && apps.open(port)}
            >
              <PortIcon port={port} />
              <span className={css.name}>{placeOf(port)}</span>
              <span className={css.port}>
                {port.port}
                {busy ? <Spinner /> : <ArrowUpRight size={12} weight="bold" aria-hidden="true" />}
              </span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
