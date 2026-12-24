import { Dialog as Base } from "@base-ui/react/dialog";
import type { Session } from "@/lib/api";
import { t } from "@/lib/text";
import { Button, Popup } from "@/ui";
import { TerminalView } from "../terminal/TerminalView";
import css from "./tools.module.css";

/** Vrai terminal ouvert le temps d'une opération. Un mot de passe s'y tape sans être enregistré. */
export function TerminalDialog({
  server,
  session,
  title,
  help,
  done,
  onClose,
}: {
  server: string;
  session: Session;
  title: string;
  help: string;
  done: boolean;
  onClose: () => void;
}) {
  return (
    <Base.Root open onOpenChange={(open) => !open && onClose()} disablePointerDismissal>
      <Base.Portal>
        <Base.Backdrop className={css.backdrop} />
        <Popup className={`glass ${css.login}`}>
          <header>
            <div>
              <Base.Title>{title}</Base.Title>
              {!done && <p>{help}</p>}
            </div>
            <Button variant={done ? "primary" : "quiet"} onClick={onClose}>
              {t.common.close}
            </Button>
          </header>
          <TerminalView server={server} session={session.id} active onClose={onClose} />
        </Popup>
      </Base.Portal>
    </Base.Root>
  );
}
