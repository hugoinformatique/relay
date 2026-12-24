import { ArrowSquareOut } from "@phosphor-icons/react";
import { client } from "@/lib/server";
import { t } from "@/lib/text";
import { transport } from "@/lib/transport";
import { Button } from "@/ui";

/** Relit ce qui est installé : aucun événement ne l'annonce. */
export const refresh = (server: string) =>
  Promise.all(
    ["/v1/library", "/v1/config/skills"].map((path) =>
      client.invalidateQueries({
        queryKey: [server, path === "/v1/library" ? "library" : "config", path],
      }),
    ),
  );

export const bankPath = (source: string) => `/v1/library/bank?source=${encodeURIComponent(source)}`;

export function GithubLink({ path }: { path: string }) {
  return (
    <Button
      variant="plain"
      onClick={() => void transport().then((app) => app.openUrl(`https://github.com/${path}`))}
    >
      {t.library.onGithub}
      <ArrowSquareOut size={14} aria-hidden="true" />
    </Button>
  );
}
