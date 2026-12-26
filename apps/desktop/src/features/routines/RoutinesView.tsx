import { Page } from "@/app/Page";
import { t } from "@/lib/text";

/** Tâches que le serveur lance seul, à l'heure dite. */
export function RoutinesView() {
  return (
    <Page title={t.shell.nav.routines}>
      <p />
    </Page>
  );
}
