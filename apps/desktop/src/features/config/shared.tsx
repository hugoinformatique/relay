import type { Account, Schemas } from "@/lib/api";
import { tilde } from "@/lib/format";
import { t } from "@/lib/text";
import { Notice } from "@/ui";
import css from "./config.module.css";

export const toolName = (tool: Schemas["ToolId"]) => (tool === "claude" ? "Claude Code" : "Codex");

/** Ce qu'il faut pour écrire les chemins et les comptes comme l'utilisateur les connaît. */
export interface Context {
  short: (path: string) => string;
  accountName: (id: string | null | undefined) => string | undefined;
}

export function context(accounts: Account[] | undefined): Context {
  // L'agent ne donne pas le dossier personnel : on le déduit du compte d'origine.
  const home = accounts
    ?.find((account) => account.default)
    ?.config_dir.replace(/\/\.(claude|codex)$/, "");
  return {
    short: (path) => tilde(path, home),
    // Un seul compte par outil : le nommer n'apprendrait rien.
    accountName: (id) => {
      const account = accounts?.find((a) => a.id === id);
      const several = accounts?.filter((a) => a.tool === account?.tool).length ?? 0;
      return several > 1 ? account?.label : undefined;
    },
  };
}

export const folder = (path: string) => path.split("/").filter(Boolean).at(-1) ?? path;

/** « Claude Code, projet atelier-velo » : l'outil, la portée, et le compte s'il y en a plusieurs. */
export function origin(
  item: {
    tool: Schemas["ToolId"];
    scope: Schemas["Scope"];
    project_path?: string | null;
    account_id?: string | null;
  },
  { accountName }: Context,
): string {
  const scope = t.config.scope[item.scope].toLowerCase();
  const where = item.project_path ? `${scope} ${folder(item.project_path)}` : scope;
  return [toolName(item.tool), where, accountName(item.account_id)].filter(Boolean).join(", ");
}

export function Problems({
  problems,
  short,
}: {
  problems: Schemas["ConfigProblem"][];
  short: Context["short"];
}) {
  return problems.map((problem) => (
    <Notice key={`${problem.path} ${problem.message}`} tone="warn" title={t.config.problem}>
      <p className={css.path} data-selectable>
        {short(problem.path)}
      </p>
      <p>{problem.message}</p>
    </Notice>
  ));
}
