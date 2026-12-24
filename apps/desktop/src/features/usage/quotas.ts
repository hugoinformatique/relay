import { useEffect } from "react";
import { useAccounts } from "@/features/tools/signIn";
import type { Account, Schemas, Session } from "@/lib/api";
import { percent, when } from "@/lib/format";
import { useApi } from "@/lib/server";
import { t } from "@/lib/text";
import { advise, rank, readingOf, type Advice, type Candidate } from "./advice";
import { useNow } from "./data";

/** Compte dont une session se sert : le sien, sinon celui par défaut de l'outil. */
export const accountOf = (session: Session, accounts: Account[] | undefined) =>
  accounts?.find((account) =>
    session.account_id
      ? account.id === session.account_id
      : account.tool === session.kind && account.default,
  );

/** Nom d'un compte à côté des autres du même outil. Celui d'origine porte le nom de l'outil lui-même. */
export const nameOf = (account: Account) => (account.default ? t.usage.quota.main : account.label);

/** Pourquoi ce compte est conseillé, en une phrase. */
export function why({ reason, only }: Advice, now: number): string {
  const words = t.usage.quota;
  if (reason.kind === "blocked") {
    return words.blocked(reason.resetsAt === null ? undefined : when(reason.resetsAt, now));
  }
  if (reason.kind === "expiring") {
    const minutes = Math.ceil((reason.resetsAt - now) / 60_000);
    return words.expiring(words.spans[reason.window], minutes, percent(reason.rest));
  }
  if (only) return words.others;
  if (reason.kind === "unknown") return words.noLimits;
  return words[reason.kind](percent(reason.rest));
}

/**
 * Les comptes du serveur, ce qui reste à chacun et le compte à conseiller. `fresh` relit les limites à
 * l'ouverture, là où un choix en dépend.
 */
export function useQuotas(server: string, fresh = false) {
  const accounts = useAccounts(server).data?.accounts;
  const usage = useApi<Schemas["Usage"]>(server, "usage", "/v1/usage?days=30");
  const sessions = useApi<Session[]>(server, "sessions", "/v1/sessions").data;
  const now = useNow();

  // Une première lecture sans rien trouver ne produit aucun événement : on redemande.
  const { refetch, dataUpdatedAt } = usage;
  const indexing = usage.data?.indexing ?? false;
  useEffect(() => {
    if (!indexing) return;
    const timer = setTimeout(() => void refetch({ cancelRefetch: false }), 3000);
    return () => clearTimeout(timer);
  }, [indexing, refetch, dataUpdatedAt]);

  useEffect(() => {
    if (fresh) void refetch({ cancelRefetch: false });
  }, [fresh, refetch]);

  const usageOf = (id: string) => usage.data?.accounts.find((entry) => entry.account_id === id);
  const candidates = (tool: string): Candidate[] => {
    const refused = new Set(
      sessions
        ?.filter((session) => session.limited && session.kind === tool)
        .map((session) => accountOf(session, accounts)?.id),
    );
    return (accounts ?? [])
      .filter((account) => account.tool === tool)
      .map(({ id, default: main, login }) => ({
        id,
        default: main,
        login,
        usage: usageOf(id),
        refused: refused.has(id),
      }));
  };

  return {
    accounts,
    now,
    reading: (id: string) => readingOf(usageOf(id), now),
    advice: (tool: string): Advice | undefined => advise(candidates(tool), now),
    /** Les autres comptes connectés du même outil, le meilleur en premier. */
    others: (tool: string, current: string | undefined): Advice[] =>
      rank(
        candidates(tool).filter((account) => account.id !== current),
        now,
      ),
  };
}

export type Quotas = ReturnType<typeof useQuotas>;
