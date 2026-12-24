import { limitOf } from "@/features/usage/advice";
import { QuotaBars } from "@/features/usage/Quota";
import { accountOf, nameOf, type Quotas } from "@/features/usage/quotas";
import type { Session } from "@/lib/api";
import { when } from "@/lib/format";
import { t } from "@/lib/text";
import { chats } from "./layout";
import css from "./shell.module.css";

const text = t.usage.quota;

/** Sous une session d'agent : son compte et ce qu'il lui reste. */
export function AccountLine({
  session,
  quotas,
  onSwitch,
  onUsage,
}: {
  session: Session;
  quotas: Quotas;
  onSwitch: () => void;
  onUsage: () => void;
}) {
  if (!chats(session.kind)) return null;
  const account = accountOf(session, quotas.accounts);
  if (!account) return null;
  const several = quotas.accounts!.filter((other) => other.tool === account.tool).length > 1;
  const reading = quotas.reading(account.id);
  const limit = limitOf(reading, session.limited);
  const until = limit?.until == null ? undefined : when(limit.until, quotas.now);
  const reached = limit && text.reached(until);
  const action = several ? text.change(nameOf(account)) : text.seeUsage;
  return (
    // Le clic des barres remonte jusqu'ici ; au clavier, le bouton couvre la ligne.
    <div className={css.quota} onClick={several ? onSwitch : onUsage}>
      <button type="button" aria-label={reached ? `${reached}, ${action}` : action} />
      {/* Un seul compte : les barres prennent la place du nom. */}
      {several && (
        <span className={css.name} aria-hidden="true">
          {nameOf(account)}
        </span>
      )}
      {reached ? (
        <span className={css.reached} title={reached}>
          {several ? text.reachedShort(until) : reached}
        </span>
      ) : (
        <QuotaBars account={nameOf(account)} reading={reading} now={quotas.now} />
      )}
    </div>
  );
}
