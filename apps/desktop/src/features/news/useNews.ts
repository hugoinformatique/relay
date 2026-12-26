import { useCallback, useEffect, useState } from "react";
import type { AppState } from "@/lib/api";
import { client } from "@/lib/server";
import { call } from "@/lib/transport";
import { unseen, type News } from "./notes";

/** Une version n'est annoncée qu'une fois : la mémoriser dès qu'elle est à l'écran. */
function remember(version: string): void {
  client.setQueryData<AppState>(["state"], (old) => old && { ...old, seen_version: version });
  // Non enregistrée, elle reviendra au lancement suivant : rien à dire de plus.
  void call("news_seen", { version }).catch(() => undefined);
}

/**
 * Les nouveautés à montrer, décidées une seule fois, à la première lecture de l'état : ensuite, poser un
 * premier serveur ferait passer une installation neuve pour une mise à jour.
 */
export function useNews(state: AppState | undefined) {
  const [decided, setDecided] = useState<{ news: News | undefined }>();
  if (state && !decided) {
    const configured = state.servers.some(({ step }) => step === "done");
    setDecided({ news: unseen(state.version, state.seen_version, configured) });
  }
  const quiet =
    decided && !decided.news && state && state.seen_version !== state.version
      ? state.version
      : undefined;
  useEffect(() => {
    if (quiet) remember(quiet);
  }, [quiet]);
  const version = state?.version;
  const seen = useCallback(() => {
    if (version) remember(version);
  }, [version]);
  const close = useCallback(() => setDecided({ news: undefined }), []);
  return { pending: decided?.news, seen, close };
}
