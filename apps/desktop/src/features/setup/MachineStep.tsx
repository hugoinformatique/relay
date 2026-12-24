import { useState } from "react";
import { t } from "@/lib/text";
import { transport } from "@/lib/transport";
import { Button, Command, Notice, Segments } from "@/ui";
import { Step } from "./Setup";
import css from "./setup.module.css";

const text = t.setup.machine;
export const TAILSCALE_MAC = "https://tailscale.com/download/mac";
export const TAILSCALE_LINUX =
  "curl -fsSL https://tailscale.com/install.sh | sh\nsudo tailscale up";
const SSH = "sudo apt install -y openssh-server";

/** Comment joindre la machine : son adresse sur place, ou celle que donne Tailscale. */
export type Reach = "local" | "tailscale";

/** Prépare une machine que l'on possède déjà, selon l'endroit où elle se trouve. */
export function MachineStep({
  onNext,
  onBack,
}: {
  onNext: (reach: Reach) => void;
  onBack: () => void;
}) {
  const [system, setSystem] = useState<"linux" | "mac">("linux");
  const [where, setWhere] = useState<"here" | "away">("here");
  const [tailscale, setTailscale] = useState<"yes" | "no">("no");
  const ready = tailscale === "yes";
  // Hors du réseau local, rien d'autre que Tailscale ne la rend joignable sans ouvrir la box.
  const reach: Reach = ready || where === "away" ? "tailscale" : "local";
  return (
    <Step title={text.title}>
      <div className={css.questions}>
        <Ask label={text.system}>
          <Segments
            label={text.system}
            value={system}
            onChange={setSystem}
            options={[
              { value: "linux", label: text.linux },
              { value: "mac", label: text.mac },
            ]}
          />
        </Ask>
        {system === "linux" && (
          <>
            <Ask label={text.where}>
              <Segments
                label={text.where}
                value={where}
                onChange={setWhere}
                options={[
                  { value: "here", label: text.here },
                  { value: "away", label: text.away },
                ]}
              />
            </Ask>
            <Ask label={text.tailscale} hint={text.tailscaleHint}>
              <Segments
                label={text.tailscale}
                value={tailscale}
                onChange={setTailscale}
                options={[
                  { value: "no", label: text.notYet },
                  { value: "yes", label: text.onBoth },
                ]}
              />
            </Ask>
          </>
        )}
      </div>
      {system === "mac" ? (
        <Notice title={text.macLater}>{text.macLaterBody}</Notice>
      ) : (
        <ol className={css.todo}>
          {!ready && where === "away" && (
            <li>
              <p>{text.onThisMac}</p>
              <Button onClick={() => void transport().then((app) => app.openUrl(TAILSCALE_MAC))}>
                {text.download}
              </Button>
            </li>
          )}
          <li>
            <p>{text.onMachine}</p>
            <Command>{!ready && where === "away" ? `${SSH}\n${TAILSCALE_LINUX}` : SSH}</Command>
            <small>{text.installs(!ready && where === "away")}</small>
          </li>
          <li>
            <p>{reach === "local" ? text.readLocal : text.readTailscale}</p>
            <Command>{reach === "local" ? "hostname -I" : "tailscale ip -4"}</Command>
          </li>
        </ol>
      )}
      {system === "linux" && reach === "local" && <p className={css.note}>{text.localOnly}</p>}
      <div className={css.actions}>
        {system === "linux" && (
          <Button variant="primary" size="large" onClick={() => onNext(reach)}>
            {text.next}
          </Button>
        )}
        <Button variant="plain" size="large" onClick={onBack}>
          {t.common.back}
        </Button>
      </div>
    </Step>
  );
}

function Ask({
  label,
  hint,
  children,
}: {
  label: string;
  hint?: string;
  children: React.ReactNode;
}) {
  return (
    <div className={css.ask}>
      <p aria-hidden="true">{label}</p>
      {children}
      {hint && <small>{hint}</small>}
    </div>
  );
}
