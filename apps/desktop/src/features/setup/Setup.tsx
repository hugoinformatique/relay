import { useEffect, useRef, useState, type ReactNode } from "react";
import type { Facts, Server, SetupStep } from "@/lib/api";
import { refreshState, useAppState } from "@/lib/server";
import { t } from "@/lib/text";
import { call } from "@/lib/transport";
import { Button } from "@/ui";
import { ForgetDialog } from "../settings/ForgetDialog";
import { AgentStep } from "./AgentStep";
import { ChooseStep } from "./ChooseStep";
import { MachineStep, type Reach } from "./MachineStep";
import { NetworkStep } from "./NetworkStep";
import { PlaceStep, type Place } from "./PlaceStep";
import { SecureStep } from "./SecureStep";
import { ServerStep } from "./ServerStep";
import css from "./setup.module.css";
import { ToolsStep } from "./ToolsStep";
import { VerifyStep } from "./VerifyStep";

const ORDER = ["place", "server", "network", "agent", "secure", "tools", "verify"] as const;
type Stage = (typeof ORDER)[number];

/** Avant la connexion, rien n'existe encore côté cœur : le chemin choisi vit ici. */
type Path = { at: Place | "place" } | { at: "server"; reach: "vps" | Reach; from: Path };
const START: Path = { at: "place" };

export function Setup({
  server,
  back,
  onBack,
  onLogin,
  onDone,
}: {
  server: Server | undefined;
  /** Nom d'un serveur déjà prêt, où l'on peut revenir. */
  back?: string | undefined;
  onBack?: () => void;
  onLogin?: (server: string) => void;
  onDone: () => void;
}) {
  const device = useAppState().data?.device;
  const [facts, setFacts] = useState<Facts>();
  const [path, setPath] = useState<Path>(START);
  const [ready, setReady] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const stage: Stage = !server
    ? path.at === "server"
      ? "server"
      : "place"
    : server.step === "done"
      ? "verify"
      : server.step;
  const at = ORDER.indexOf(stage);
  const last = ready || server?.step === "done";

  const go = async (step: SetupStep) => {
    if (!server) return;
    await call("setup_step", { server: server.id, step });
    await refreshState();
  };

  return (
    <div className={css.window}>
      <nav className={css.rail} aria-label={t.setup.title}>
        <ol className={css.thread}>
          <li className={css.stop} data-state="done">
            <span className={css.knot} />
            <div className={css.end}>
              {t.setup.thisMac}
              <small>{device}</small>
            </div>
          </li>
          {ORDER.map((step, index) => {
            const state = last || index < at ? "done" : index === at ? "current" : "next";
            return (
              <li
                key={step}
                className={css.stop}
                data-state={state}
                aria-current={state === "current" ? "step" : undefined}
              >
                <span className={css.knot} />
                <span>{t.setup.steps[step]}</span>
              </li>
            );
          })}
          <li className={css.stop} data-state={last ? "done" : "next"}>
            <span className={css.knot} />
            <div className={css.end}>
              {server?.name ?? t.setup.yourServer}
              {server && <small>{server.target.host}</small>}
            </div>
          </li>
        </ol>
        {back && !last && (
          <Button variant="plain" className={css.leave} onClick={onBack}>
            {t.setup.backTo(back)}
          </Button>
        )}
        {server && !last && (
          <>
            <Button variant="plain" className={css.leave} onClick={() => setLeaving(true)}>
              {t.forget.abandon}
            </Button>
            <ForgetDialog
              server={server}
              title={t.forget.abandonTitle}
              open={leaving}
              onClose={() => setLeaving(false)}
            />
          </>
        )}
      </nav>
      <main className={css.stage}>
        <div className={css.drag} data-tauri-drag-region />
        {!server && path.at === "place" ? (
          <PlaceStep
            onPick={(place) =>
              setPath(place === "vps" ? { at: "server", reach: "vps", from: START } : { at: place })
            }
          />
        ) : !server && path.at === "own" ? (
          <MachineStep
            onNext={(reach) => setPath({ at: "server", reach, from: path })}
            onBack={() => setPath(START)}
          />
        ) : !server && path.at === "unsure" ? (
          <ChooseStep
            onBought={() => setPath({ at: "server", reach: "vps", from: path })}
            onBack={() => setPath(START)}
          />
        ) : !server || stage === "server" || stage === "place" ? (
          <ServerStep
            reach={path.at === "server" ? path.reach : "vps"}
            onBack={() => setPath(path.at === "server" ? path.from : START)}
            onLogin={async ({ server, facts }) => {
              setFacts(facts);
              await refreshState();
              onLogin?.(server.id);
            }}
          />
        ) : stage === "network" ? (
          <NetworkStep server={server} facts={facts} onNext={() => go("agent")} />
        ) : stage === "agent" ? (
          <AgentStep server={server} onNext={() => go("secure")} />
        ) : stage === "secure" ? (
          <SecureStep server={server} onNext={() => go("tools")} />
        ) : stage === "tools" ? (
          <ToolsStep server={server} onNext={() => go("verify")} />
        ) : (
          <VerifyStep server={server} onReady={() => setReady(true)} onDone={onDone} />
        )}
      </main>
    </div>
  );
}

/** Cadre commun des étapes. Le titre reçoit le focus pour que le clavier et la voix suivent. */
export function Step({
  title,
  intro,
  fit = false,
  children,
}: {
  title: string;
  intro?: string;
  /** Tient dans la fenêtre : c'est au contenu de défiler. */
  fit?: boolean;
  children: ReactNode;
}) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    // Un champ déjà prêt à la saisie garde le focus.
    if (document.activeElement === document.body) heading.current?.focus();
  }, [title]);
  return (
    <section className={`glass ${css.step}`} data-fit={fit || undefined}>
      <header className={css.head}>
        <h1 ref={heading} tabIndex={-1}>
          {title}
        </h1>
        {intro && <p>{intro}</p>}
      </header>
      {children}
    </section>
  );
}
