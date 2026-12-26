import { useState } from "react";
import { useHealth } from "@/app/data";
import { Page, Section } from "@/app/Page";
import { linkText } from "@/app/Servers";
import type { useAgentUpdate, useAppUpdate } from "@/app/updates";
import { PromptSettings } from "@/features/prompts/PromptSettings";
import type { Preset } from "@/features/routines/plan";
import { ProtectionPanel } from "@/features/security/ProtectionPanel";
import { NeedsNotice } from "@/features/tools/NeedsNotice";
import { ToolList } from "@/features/tools/ToolList";
import { VoiceSetting } from "@/features/voice/VoiceSetting";
import type { Appearance, AppState, Schemas, Security, Server } from "@/lib/api";
import { ago, gigabytes, percent } from "@/lib/format";
import { api, client, refreshState, useAction, useApi, useAppState, useLink } from "@/lib/server";
import { t } from "@/lib/text";
import { call } from "@/lib/transport";
import { Button, Dialog, FailureNotice, Field, Notice, Segments } from "@/ui";
import { ForgetDialog } from "./ForgetDialog";
import { PhoneDialog } from "./PhoneDialog";
import { Roots } from "./Roots";
import { Toggle } from "./Toggle";
import css from "./settings.module.css";

const text = t.shell.settings;

export function SettingsView({
  server,
  app,
  agent,
  onNews,
  onPlan,
}: {
  server: Server;
  app: ReturnType<typeof useAppUpdate>;
  agent: ReturnType<typeof useAgentUpdate>;
  onNews: (version: string) => void;
  onPlan: (preset: Preset) => void;
}) {
  const [leaving, setLeaving] = useState(false);
  return (
    <Page title={text.title}>
      <Section title={text.appearance}>
        <Look />
      </Section>
      <Section title={text.server}>
        <ServerName key={server.name} server={server} />
        <Health server={server} />
      </Section>
      <Protection server={server} />
      <Section title={text.tools}>
        <ToolList server={server.id} full />
      </Section>
      <PromptSettings server={server.id} onPlan={onPlan} />
      <VoiceSetting server={server.id} />
      <Section title={text.roots}>
        <Roots server={server.id} />
      </Section>
      <Section title={text.devices}>
        <Devices server={server.id} />
      </Section>
      <Section title={text.agent}>
        <Agent agent={agent} />
      </Section>
      <Section title={text.app}>
        <App app={app} onNews={onNews} />
      </Section>
      <Section title={text.remove}>
        <div className={css.line}>
          <p className={css.quiet}>{text.removeBody}</p>
          <Button variant="danger" onClick={() => setLeaving(true)}>
            {text.removeAction}
          </Button>
        </div>
      </Section>
      <ForgetDialog
        server={server}
        title={text.remove}
        open={leaving}
        onClose={() => setLeaving(false)}
      />
    </Page>
  );
}

const LOOKS = (["system", "light", "dark"] as const).map((value) => ({
  value,
  label: text.appearances[value],
}));

function Look() {
  const state = useAppState().data;
  const choose = useAction(async (appearance: Appearance) => {
    // Le choix se voit tout de suite ; l'état relu fait foi, même après un échec.
    client.setQueryData<AppState>(["state"], (old) => old && { ...old, appearance });
    await call("appearance", { appearance }).finally(refreshState);
  });
  if (!state) return null;
  return (
    <>
      <Segments
        label={text.appearance}
        value={state.appearance}
        options={LOOKS}
        onChange={(value) => choose.mutate(value)}
      />
      {choose.error && <FailureNotice failure={choose.error} />}
    </>
  );
}

function ServerName({ server }: { server: Server }) {
  const [name, setName] = useState(server.name);
  const rename = useAction(async (next: string) => {
    await call("server_rename", { server: server.id, name: next });
    await refreshState();
  });
  const changed = name.trim() !== "" && name.trim() !== server.name;
  return (
    <>
      <form
        className={css.inline}
        onSubmit={(event) => {
          event.preventDefault();
          if (changed && !rename.isPending) rename.mutate(name.trim());
        }}
      >
        <Field
          label={text.serverName}
          value={name}
          onChange={(event) => setName(event.target.value)}
        />
        {changed && (
          <Button type="submit" busy={rename.isPending}>
            {t.shell.session.save}
          </Button>
        )}
      </form>
      {rename.error && <FailureNotice failure={rename.error} />}
    </>
  );
}

/** Un agent plus ancien ne sait pas le faire : la section n'apparaît pas. */
function Protection({ server }: { server: Server }) {
  const known = useApi<Security>(server.id, "security", "/v1/security").data !== undefined;
  if (!known) return null;
  return (
    <Section title={t.security.section}>
      <ProtectionPanel server={server} />
    </Section>
  );
}

function Health({ server }: { server: Server }) {
  const status = useLink(server.id);
  const { data, error } = useHealth(server.id, 5000);
  const { user, host, port } = server.target;
  const facts: [string, string | null | undefined][] = [
    [text.address, `${user}@${host}${port === 22 ? "" : `, port ${port}`}`],
    [text.link, linkText(status)],
    [text.system, data && `${data.host.os}, ${data.host.arch}`],
    [text.load, data?.cpu_percent != null ? percent(data.cpu_percent) : null],
    [text.memory, data?.memory && share(data.memory)],
    [text.disk, data?.disk && share(data.disk)],
    [text.uptime, data && ago(data.started_at_ms)],
  ];
  return (
    <>
      <dl className={css.rows}>
        {facts.map(
          ([name, value]) =>
            value && (
              <div key={name}>
                <dt>{name}</dt>
                <dd>{value}</dd>
              </div>
            ),
        )}
      </dl>
      {error && <FailureNotice failure={error} />}
      <NeedsNotice server={server.id} />
    </>
  );
}

function share(capacity: Schemas["Capacity"]): string {
  return text.of(gigabytes(capacity.available_bytes), gigabytes(capacity.total_bytes));
}

function Devices({ server }: { server: string }) {
  const devices = useApi<Schemas["Device"][]>(server, "devices", "/v1/devices");
  const [target, setTarget] = useState<Schemas["Device"]>();
  const revoke = useAction(async (id: string) => {
    await api(server, "DELETE", `/v1/devices/${id}`);
    await devices.refetch();
  });
  const [phone, setPhone] = useState({
    open: false,
    attempt: 0,
    known: new Set<string>(),
  });
  const renew = () => setPhone((now) => ({ ...now, attempt: now.attempt + 1 }));
  const close = () => {
    setTarget(undefined);
    revoke.reset();
  };
  return (
    <>
      <ul className={css.rows}>
        {devices.data?.map((device) => (
          <li key={device.id}>
            <span className={css.main}>{device.name}</span>
            <span className={css.side}>
              {device.current
                ? text.thisDevice
                : device.last_seen_ms
                  ? text.lastSeen(ago(device.last_seen_ms))
                  : text.neverSeen}
            </span>
            {!device.current && <Button onClick={() => setTarget(device)}>{text.revoke}</Button>}
          </li>
        ))}
      </ul>
      {devices.error && <FailureNotice failure={devices.error} />}
      {devices.data && (
        <div>
          <Button
            onClick={() =>
              setPhone((now) => ({
                open: true,
                attempt: now.attempt + 1,
                known: new Set(devices.data.map((device) => device.id)),
              }))
            }
          >
            {text.phone.add}
          </Button>
        </div>
      )}
      <PhoneDialog
        server={server}
        devices={devices.data ?? []}
        {...phone}
        onRenew={renew}
        onClose={() => setPhone((now) => ({ ...now, open: false }))}
      />
      <Dialog
        open={target !== undefined}
        onClose={close}
        title={text.revokeTitle(target?.name ?? "")}
        footer={
          <>
            <Button onClick={close} autoFocus>
              {t.common.cancel}
            </Button>
            <Button
              variant="danger"
              busy={revoke.isPending}
              onClick={() => target && revoke.mutate(target.id, { onSuccess: close })}
            >
              {text.revoke}
            </Button>
          </>
        }
      >
        <p>{text.revokeBody}</p>
        {revoke.error && <FailureNotice failure={revoke.error} />}
      </Dialog>
    </>
  );
}

function Agent({ agent }: { agent: ReturnType<typeof useAgentUpdate> }) {
  const version = agent.version.data;
  const { isPending, data, error } = agent.update;
  return (
    <>
      <div className={css.line}>
        <p role="status">
          {isPending
            ? text.updatingAgent
            : version &&
              (version.update_available
                ? text.agentNewer(version.installed, version.bundled)
                : text.agentVersion(version.installed))}
          {!isPending && data?.phase === "succeeded" && `. ${text.agentUpdated}`}
        </p>
        {version?.update_available && (
          <Button busy={isPending} onClick={() => agent.update.mutate()}>
            {text.updateAgent}
          </Button>
        )}
      </div>
      {data?.phase === "rolled_back" && (
        <Notice tone="warn" title={text.agentRolledBack}>
          {data.reason}
        </Notice>
      )}
      {(error ?? agent.version.error) && (
        <FailureNotice failure={(error ?? agent.version.error)!} />
      )}
    </>
  );
}

function App({
  app,
  onNews,
}: {
  app: ReturnType<typeof useAppUpdate>;
  onNews: (version: string) => void;
}) {
  const version = useAppState().data?.version;
  const { data, isFetching, isFetched } = app.check;
  const { auto, install, installed, progress, relaunch } = app;
  const choose = useAction(async (enabled: boolean) => {
    client.setQueryData<AppState>(["state"], (old) => old && { ...old, auto_update: enabled });
    await call("auto_update", { enabled }).finally(refreshState);
  });
  // Version compilée sans adresse de mise à jour : un état normal, pas une panne.
  const off = app.check.error?.code === "updates_off";
  const error = install.error ?? relaunch.error ?? (off ? null : app.check.error);
  const words = t.shell.update;
  return (
    <>
      <div className={css.line}>
        <p role="status">
          {version && text.appVersion(version)}
          {install.isPending
            ? `. ${words.installing} ${progress === null ? "" : percent(progress * 100)}`
            : installed && data
              ? `. ${words.readyBody(data.version)}`
              : data
                ? `. ${words.available} : ${data.version}`
                : !isFetching && isFetched && !error && !off && `. ${text.upToDate}`}
          {off && <span className={css.quiet}>. {text.updatesOff}</span>}
        </p>
        {version && (
          <Button variant="plain" onClick={() => onNews(version)}>
            {t.news.open}
          </Button>
        )}
        {installed ? (
          <Button variant="primary" busy={relaunch.isPending} onClick={() => relaunch.mutate()}>
            {words.relaunch}
          </Button>
        ) : data ? (
          <Button
            variant="primary"
            busy={install.isPending}
            onClick={() => install.mutate({ relaunch: true })}
          >
            {words.install}
          </Button>
        ) : off ? null : (
          <Button busy={isFetching} onClick={() => void app.check.refetch()}>
            {text.checkUpdate}
          </Button>
        )}
      </div>
      {error && <FailureNotice failure={error} />}
      {!off && (
        <Toggle
          label={words.auto}
          body={words.autoBody}
          checked={auto}
          error={choose.error}
          onChange={(enabled) => choose.mutate(enabled)}
        />
      )}
    </>
  );
}
