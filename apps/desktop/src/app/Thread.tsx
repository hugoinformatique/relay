import type { LinkStatus } from "@/lib/transport";

/** Le fil entre ce Mac et le serveur : plein quand la liaison tient, rompu sinon. */
export function Thread({ status }: { status: LinkStatus }) {
  const online = status.state === "online";
  const color = online ? "var(--accent)" : "var(--line-strong)";
  return (
    <svg width="38" height="14" viewBox="0 0 38 14" fill="none" aria-hidden="true">
      <path
        d="M11 7H27"
        stroke={color}
        strokeWidth="2"
        strokeDasharray={online ? undefined : "2.5 3"}
        style={{ transition: "stroke 200ms var(--out)" }}
      />
      <circle cx="6.5" cy="7" r="5" fill="var(--accent)" />
      <circle
        cx="31.5"
        cy="7"
        r="4"
        stroke={color}
        strokeWidth="2"
        fill={online ? "var(--accent)" : "none"}
      />
    </svg>
  );
}
