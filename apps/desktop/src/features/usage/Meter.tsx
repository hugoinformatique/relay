import { level } from "./data";
import css from "./usage.module.css";

/** Barre fine. La couleur ne change que près de la limite, toujours avec un texte à côté. */
export function Meter({ label, percent }: { label: string; percent: number }) {
  const value = Math.min(100, Math.max(0, percent));
  return (
    <div
      className={css.meter}
      data-level={level(percent)}
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(value)}
    >
      <span style={{ width: `${value}%` }} />
    </div>
  );
}
