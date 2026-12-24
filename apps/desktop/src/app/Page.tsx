import { useEffect, useRef, type ReactNode } from "react";
import css from "./page.module.css";

/** Cadre des écrans autres que le terminal. Le titre reçoit le focus à l'arrivée. */
export function Page({
  title,
  long = false,
  above,
  actions,
  children,
}: {
  title: string;
  /** Titre écrit par quelqu'un : il revient à la ligne au lieu d'être coupé. */
  long?: boolean;
  /** Retour vers la liste d'où l'on vient. */
  above?: ReactNode;
  actions?: ReactNode;
  children: ReactNode;
}) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => heading.current?.focus({ preventScroll: true }), [title]);
  return (
    <div className={css.page}>
      <div className={css.inner}>
        {above && <div className={css.above}>{above}</div>}
        <header className={css.bar} data-tauri-drag-region>
          <h1 ref={heading} tabIndex={-1} data-long={long || undefined}>
            {title}
          </h1>
          {actions}
        </header>
        {children}
      </div>
    </div>
  );
}

export function Section({
  title,
  actions,
  children,
}: {
  title: string;
  actions?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className={css.section}>
      <header>
        <h2>{title}</h2>
        {actions}
      </header>
      {children}
    </section>
  );
}
