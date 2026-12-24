import { GithubLogo, TerminalWindow } from "@phosphor-icons/react";
import type { Session } from "@/lib/api";

/** Logos des éditeurs, un fichier par outil. Origine et droits : `logos/LISEZMOI.md`. */
const files = import.meta.glob<string>("./logos/*.svg", {
  query: "?raw",
  import: "default",
  eager: true,
});
const drawings = new Map(
  Object.entries(files).map(([path, svg]) => [
    path.replace(/^.*\/|\.svg$/g, ""),
    svg.replace(/^<svg[^>]*>|<\/svg>\s*$/g, ""),
  ]),
);

/** Logo d'un outil ; un terminal pour ceux dont l'éditeur n'en fournit pas. */
export function Logo({ id, size = 16 }: { id: string; size?: number }) {
  if (id === "github") return <GithubLogo size={size} weight="fill" aria-hidden="true" />;
  const drawing = drawings.get(id);
  if (!drawing) return <TerminalWindow size={size} aria-hidden="true" />;
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="currentColor"
      fillRule="evenodd"
      aria-hidden="true"
      data-logo={id}
      // Dessins livrés avec l'app, jamais reçus du serveur.
      dangerouslySetInnerHTML={{ __html: drawing }}
    />
  );
}

/** Ce qui tourne dans une session, ou ce que l'on s'apprête à y ouvrir. */
export type Runs = Pick<Session, "kind" | "assistant">;

export function KindIcon({ of, size }: { of: Runs; size?: number }) {
  return <Logo id={of.kind === "assistant" ? (of.assistant ?? "") : of.kind} size={size} />;
}
