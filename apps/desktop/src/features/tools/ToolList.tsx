import { DotsThree } from "@phosphor-icons/react";
import { useState } from "react";
import { ServerToggle } from "@/features/settings/Toggle";
import { useCan } from "@/app/data";
import type { Account, Schemas, Tool } from "@/lib/api";
import { api, useAction, useApi, useLink } from "@/lib/server";
import { t } from "@/lib/text";
import { Button, Dialog, FailureNotice, Field, Menu, MenuItem, Notice, Spinner } from "@/ui";
import { Assistants, useAssistants } from "./Assistants";
import { Logo } from "./icons";
import { JobProgress } from "./JobProgress";
import { daysLeft, useAccounts, useSignIn } from "./signIn";
import { useTool } from "./useTool";
import css from "./tools.module.css";

const text = t.tools;

export const useTools = (server: string, latest = false) =>
  useApi<Tool[]>(server, "tools", latest ? "/v1/tools?latest=true" : "/v1/tools");

/** Au moins un outil prêt. Merja ne sait pas si ceux du catalogue sont connectés : installés suffit. */
export function useToolsReady(server: string): boolean {
  const tools = useTools(server).data;
  const accounts = useAccounts(server).data?.accounts;
  const others = useAssistants(server).data;
  const connected = tools?.some(
    (tool) =>
      tool.installed &&
      accounts?.some((account) => account.tool === tool.id && account.login === "logged_in"),
  );
  if (connected) return true;
  return others?.some((other) => other.installed) ?? false;
}

export function ToolList({ server, full = false }: { server: string; full?: boolean }) {
  const tools = useTools(server, full);
  const accounts = useAccounts(server);
  const link = useLink(server);
  if (tools.error) return <FailureNotice failure={tools.error} />;
  if (!tools.data) {
    return link.state === "offline" ? (
      <Notice tone="warn" title={t.failure("offline").what}>
        {t.failure("offline").fix}
      </Notice>
    ) : (
      <Spinner />
    );
  }
  return (
    <div className={css.all}>
      <ul className={css.list}>
        {tools.data.map((tool) => (
          <ToolRow
            key={tool.id}
            server={server}
            tool={tool}
            accounts={accounts.data?.accounts.filter((account) => account.tool === tool.id)}
            detected={accounts.data?.detected.filter((account) => account.tool === tool.id)}
            full={full}
          />
        ))}
      </ul>
      <Assistants server={server} />
      {full && (
        <>
          <ServerToggle
            server={server}
            topic="tools"
            path="/v1/tools/auto-update"
            label={text.auto}
            body={text.autoBody}
          />
          <ServerToggle
            server={server}
            topic="tools"
            path="/v1/folders/trust"
            label={t.shell.settings.trust}
            body={t.shell.settings.trustBody}
          />
          <ServerToggle
            server={server}
            topic="tools"
            path="/v1/tools/captures"
            label={t.shell.settings.captures}
            body={t.shell.settings.capturesBody}
          />
        </>
      )}
    </div>
  );
}

function ToolRow({
  server,
  tool,
  accounts,
  detected,
  full,
}: {
  server: string;
  tool: Tool;
  accounts: Account[] | undefined;
  /** Dossiers de comptes repérés sur le serveur, pas encore ajoutés. */
  detected: Schemas["DetectedAccount"][] | undefined;
  full: boolean;
}) {
  const [adding, setAdding] = useState(false);
  const { job, running, error, install, update, question } = useTool(
    server,
    { kind: tool.id },
    tool.name,
  );
  // Un seul compte, celui d'origine : inutile de lui consacrer une ligne.
  const only = !full && accounts?.length === 1 && accounts[0]?.default ? accounts[0] : undefined;
  const version = tool.version ? text.version(tool.version) : text.versionUnknown;
  const status = !tool.installed
    ? text.missing
    : tool.update_available && tool.latest_version
      ? text.newer(version, tool.latest_version)
      : version;
  const signedIn = only && tool.installed ? `${t.format.comma}${loginText(only)}` : "";

  return (
    <li className={css.tool}>
      <div className={css.head}>
        <Logo id={tool.id} size={20} />
        <div className={css.name}>
          <strong>{tool.name}</strong>
          <small>
            {status}
            {signedIn}
          </small>
        </div>
        {!tool.installed ? (
          <Button busy={running} onClick={() => install()}>
            {text.install(tool.name)}
          </Button>
        ) : (
          tool.update_available &&
          tool.update_command && (
            <Button busy={running} onClick={update}>
              {text.update}
            </Button>
          )
        )}
        {only && tool.installed && <SignIn server={server} account={only} />}
        {full && tool.installed && (
          <Button variant="plain" onClick={() => setAdding(true)}>
            {text.addAccount}
          </Button>
        )}
      </div>
      {error && <FailureNotice failure={error} />}
      {question}
      {job && job.state !== "succeeded" && <JobProgress job={job} name={tool.name} />}
      {tool.installed && !only && accounts && accounts.length > 0 && (
        <ul className={css.accounts}>
          {accounts.map((account) => (
            <AccountRow key={account.id} server={server} account={account} full={full} />
          ))}
        </ul>
      )}
      {full && detected && detected.length > 0 && (
        <ul className={css.accounts}>
          {detected.map((account) => (
            <DetectedRow key={account.config_dir} server={server} account={account} />
          ))}
        </ul>
      )}
      {adding && <AddAccount server={server} tool={tool} onClose={() => setAdding(false)} />}
    </li>
  );
}

const loginText = (account: Account) => {
  const days = daysLeft(account);
  return days === undefined ? text.login[account.login] : text.expires(days);
};

function SignIn({ server, account }: { server: string; account: Account }) {
  const signIn = useSignIn(server);
  return (
    <>
      {(account.login !== "logged_in" || daysLeft(account) !== undefined) && (
        <Button busy={signIn.pending} onClick={() => signIn.start(account)}>
          {account.login === "logged_in" ? text.signInAgain : text.signIn}
        </Button>
      )}
      {signIn.error && <FailureNotice failure={signIn.error} />}
      {signIn.terminal}
    </>
  );
}

/** Un compte déjà présent sur le serveur s'ajoute en un geste. */
function DetectedRow({
  server,
  account: { tool, label, config_dir },
}: {
  server: string;
  account: Schemas["DetectedAccount"];
}) {
  const add = useAction(() => api(server, "POST", "/v1/accounts", { tool, label, config_dir }));
  return (
    <li className={css.account}>
      <div>
        {label} <small>{text.found(config_dir)}</small>
        {add.error && <FailureNotice failure={add.error} />}
      </div>
      <Button busy={add.isPending} aria-label={text.adopt(label)} onClick={() => add.mutate()}>
        {text.addFound}
      </Button>
    </li>
  );
}

function AccountRow({
  server,
  account,
  full,
}: {
  server: string;
  account: Account;
  full: boolean;
}) {
  const signIn = useSignIn(server);
  const remove = useAction(() => api(server, "DELETE", `/v1/accounts/${account.id}`));
  const renames = useCan(server)("accounts.rename");
  const [renaming, setRenaming] = useState(false);
  const plain = account.default && account.label === t.shell.session.kinds[account.tool];
  const connected = account.login === "logged_in";
  const ending = daysLeft(account) !== undefined;
  const who = t.format.list([account.identity, account.plan]);
  const failure = signIn.error ?? remove.error;
  return (
    <li className={css.account}>
      <div>
        {/* Le compte d'origine porte le nom de l'outil : son adresse le désigne mieux. */}
        {plain && who ? who : account.label}{" "}
        <small data-ok={(connected && !ending) || undefined}>
          {connected && !ending ? (!plain && who) || text.connected : loginText(account)}
        </small>
        {failure && <FailureNotice failure={failure} />}
      </div>
      {(!connected || ending) && (
        <Button busy={signIn.pending} onClick={() => signIn.start(account)}>
          {connected ? text.signInAgain : text.signIn}
        </Button>
      )}
      {full && (
        <Menu
          align="end"
          trigger={
            <Button variant="plain" size="square" aria-label={text.accountActions(account.label)}>
              <DotsThree size={18} weight="bold" />
            </Button>
          }
        >
          <MenuItem onSelect={() => signIn.start(account)}>
            {connected ? text.signInAgain : text.signIn}
          </MenuItem>
          {renames && <MenuItem onSelect={() => setRenaming(true)}>{text.rename}</MenuItem>}
          {!account.default && (
            <MenuItem tone="danger" onSelect={() => remove.mutate()}>
              {text.removeAccount}
            </MenuItem>
          )}
        </Menu>
      )}
      {signIn.terminal}
      {renaming && (
        <RenameAccount server={server} account={account} onClose={() => setRenaming(false)} />
      )}
    </li>
  );
}

function RenameAccount({
  server,
  account,
  onClose,
}: {
  server: string;
  account: Account;
  onClose: () => void;
}) {
  const [label, setLabel] = useState(account.label);
  const rename = useAction((next: string) =>
    api(server, "PATCH", `/v1/accounts/${account.id}`, { label: next }),
  );
  return (
    <Dialog
      open
      onClose={onClose}
      title={text.renameTitle}
      footer={
        <>
          <Button onClick={onClose}>{t.common.cancel}</Button>
          <Button variant="primary" type="submit" form="rename-account" busy={rename.isPending}>
            {t.shell.session.save}
          </Button>
        </>
      }
    >
      <form
        id="rename-account"
        className={css.add}
        onSubmit={(event) => {
          event.preventDefault();
          if (label.trim() && !rename.isPending) {
            rename.mutate(label.trim(), { onSuccess: onClose });
          }
        }}
      >
        <Field
          label={text.accountName}
          value={label}
          autoFocus
          onFocus={(event) => event.target.select()}
          error={label.trim() ? null : text.accountMissing}
          onChange={(event) => setLabel(event.target.value)}
        />
        {rename.error && <FailureNotice failure={rename.error} />}
      </form>
    </Dialog>
  );
}

function AddAccount({
  server,
  tool,
  onClose,
}: {
  server: string;
  tool: Tool;
  onClose: () => void;
}) {
  const [label, setLabel] = useState("");
  const [tried, setTried] = useState(false);
  const add = useAction((name: string) =>
    api(server, "POST", "/v1/accounts", { tool: tool.id, label: name }),
  );
  return (
    <Dialog
      open
      onClose={onClose}
      title={text.addTitle(tool.name)}
      footer={
        <>
          <Button variant="plain" onClick={onClose}>
            {t.common.cancel}
          </Button>
          <Button variant="primary" type="submit" form="add-account" busy={add.isPending}>
            {text.addAccount}
          </Button>
        </>
      }
    >
      <form
        id="add-account"
        className={css.add}
        onSubmit={(event) => {
          event.preventDefault();
          setTried(true);
          if (label.trim() && !add.isPending) add.mutate(label.trim(), { onSuccess: onClose });
        }}
      >
        <Field
          label={text.accountName}
          hint={text.accountHint}
          placeholder={text.accountExample}
          value={label}
          autoFocus
          error={tried && !label.trim() ? text.accountMissing : null}
          onChange={(event) => setLabel(event.target.value)}
        />
        {add.error && <FailureNotice failure={add.error} />}
      </form>
    </Dialog>
  );
}
