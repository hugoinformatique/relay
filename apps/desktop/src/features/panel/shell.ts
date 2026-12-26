import { draftOf, prepare } from "@/features/chat/Composer";
import { transport } from "@/lib/transport";

export function hidePanel(): void {
  void transport().then((app) => app.shell?.("panel_hide"));
}

/** La grande fenêtre, sur cette session s'il y en a une. Le brouillon y déménage : jamais en double. */
export function openRelay(target?: {
  server: string;
  session: string;
  mode?: "chat" | "terminal";
}) {
  const draft = target?.mode === "chat" ? draftOf(target.session) : "";
  void transport().then(async (app) => {
    await app.shell?.("panel_open", { ...target, draft: draft || null });
    if (draft) prepare(target?.session ?? "", "");
  });
}
