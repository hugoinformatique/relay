import type { Server } from "@/lib/api";
import { t } from "@/lib/text";
import { Button } from "@/ui";
import { ProtectionPanel } from "../security/ProtectionPanel";
import { Step } from "./Setup";

const text = t.setup.secure;
const LOOK = { nothing: "primary", choice: "plain", blocked: "quiet" } as const;

export function SecureStep({ server, onNext }: { server: Server; onNext: () => Promise<void> }) {
  return (
    <Step title={text.title} intro={text.intro} fit>
      <ProtectionPanel
        server={server}
        actions={(left) => (
          <Button variant={LOOK[left]} size="large" onClick={onNext}>
            {left === "choice" ? text.later : t.common.continue}
          </Button>
        )}
      />
    </Step>
  );
}
