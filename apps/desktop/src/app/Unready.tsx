import { useLink } from "@/lib/server";
import type { Failure } from "@/lib/transport";
import { t } from "@/lib/text";
import { Empty, FailureNotice, Spinner } from "@/ui";
import { useHealth } from "./data";
import css from "./page.module.css";

/**
 * Ce qu'un écran montre tant qu'il n'a rien à lire : agent trop ancien, serveur hors ligne,
 * chargement ou échec. Rend `null` quand les données sont là.
 */
export function useUnready(
  server: string,
  capability: string,
  query: { data: unknown; error: Failure | null },
  words: { loading: string; offline: string; outdated: string },
) {
  const known = useHealth(server).data?.capabilities;
  const offline = useLink(server).state === "offline";
  if (known && !known.includes(capability)) {
    return <Empty title={words.outdated}>{t.failure("route_not_found").fix}</Empty>;
  }
  // Ce qui a déjà été lu reste affiché quand le serveur se tait.
  if (query.data !== undefined) return null;
  if (query.error) return <FailureNotice failure={query.error} />;
  return (
    <p className={css.wait} role="status">
      {offline ? (
        words.offline
      ) : (
        <>
          <Spinner /> {words.loading}
        </>
      )}
    </p>
  );
}
