import { useQuery } from "@tanstack/react-query";
import type { Facts, Network, Server } from "@/lib/api";
import { t } from "@/lib/text";
import { call, transport, type Failure } from "@/lib/transport";
import { Button, Command, Ends, FailureNotice, Notice, Spinner } from "@/ui";
import { TAILSCALE_LINUX, TAILSCALE_MAC } from "./MachineStep";
import { Step } from "./Setup";
import css from "./setup.module.css";

const text = t.setup.network;

function state(installed: boolean, running: boolean): string {
  return running ? text.connected : installed ? text.stopped : text.missing;
}

export function NetworkStep({
  server,
  facts,
  onNext,
}: {
  server: Server;
  facts: Facts | undefined;
  onNext: () => Promise<void>;
}) {
  const check = useQuery<Network, Failure>({
    queryKey: [server.id, "network"],
    queryFn: () => call<Network>("network_check", { server: server.id }),
    gcTime: 0,
  });
  const network = check.data;

  if (!network) {
    return (
      <Step title={text.checking}>
        {check.error ? (
          <FailureNotice
            failure={check.error}
            action={
              <Button onClick={() => void check.refetch()} busy={check.isFetching}>
                {t.common.retry}
              </Button>
            }
          />
        ) : (
          <Spinner />
        )}
      </Step>
    );
  }

  const apart = network.local_running && network.remote_running && !network.reachable;
  return (
    <Step
      title={network.reachable ? text.direct : text.tunnel}
      intro={network.reachable ? text.directBody : text.tunnelBody}
    >
      <Ends
        joined={network.reachable}
        mac={
          <>
            <strong>{text.thisMac}</strong>
            <small>{state(network.local_installed, network.local_running)}</small>
          </>
        }
        server={
          <>
            <strong>{server.name}</strong>
            <small>{state(network.remote_installed, network.remote_running)}</small>
          </>
        }
      />
      {apart && <Notice tone="warn" title={text.apart} />}
      {!network.reachable && !network.remote_running && (
        <div className={css.key}>
          <p className={css.note}>{text.serverCommands}</p>
          <Command>
            {network.remote_installed
              ? "sudo tailscale up"
              : facts?.root
                ? TAILSCALE_LINUX.replace("sudo ", "")
                : TAILSCALE_LINUX}
          </Command>
        </div>
      )}
      {!network.reachable && network.local_installed && !network.local_running && (
        <p className={css.note}>{text.openMac}</p>
      )}
      <div className={css.actions}>
        <Button variant="primary" size="large" onClick={onNext}>
          {network.reachable ? t.common.continue : text.continueTunnel}
        </Button>
        {!network.reachable && (
          <>
            {!network.local_installed && (
              <Button
                size="large"
                onClick={() => void transport().then((app) => app.openUrl(TAILSCALE_MAC))}
              >
                {text.installMac}
              </Button>
            )}
            <Button
              variant="plain"
              size="large"
              busy={check.isFetching}
              onClick={() => void check.refetch()}
            >
              {text.checkAgain}
            </Button>
          </>
        )}
      </div>
    </Step>
  );
}
