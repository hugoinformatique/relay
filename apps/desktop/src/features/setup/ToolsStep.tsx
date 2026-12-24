import type { Server } from "@/lib/api";
import { t } from "@/lib/text";
import { Button } from "@/ui";
import { NeedsNotice } from "../tools/NeedsNotice";
import { ToolList, useToolsReady } from "../tools/ToolList";
import { Step } from "./Setup";
import css from "./setup.module.css";

export function ToolsStep({ server, onNext }: { server: Server; onNext: () => Promise<void> }) {
  const ready = useToolsReady(server.id);
  return (
    <Step title={t.setup.tools.title} intro={t.setup.tools.intro}>
      <NeedsNotice server={server.id} only="curl" />
      <ToolList server={server.id} />
      <div className={css.actions}>
        <Button variant={ready ? "primary" : "quiet"} size="large" onClick={onNext}>
          {ready ? t.common.continue : t.setup.tools.skip}
        </Button>
      </div>
    </Step>
  );
}
