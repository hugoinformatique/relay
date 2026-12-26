import { ArrowLeft, ArrowSquareOut, Plus } from "@phosphor-icons/react";
import { focusManager, QueryClientProvider } from "@tanstack/react-query";
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import type { Server, Session } from "@/lib/api";
import { client, doze, refreshState, useAppState } from "@/lib/server";
import { isAppShortcut } from "@/lib/shortcuts";
import { t } from "@/lib/text";
import { call } from "@/lib/transport";
import { Button, Empty, FailureNotice, IconButton, Provider, Spinner } from "@/ui";
import { Fresh } from "./Fresh";
import { Home } from "./Home";
import css from "./panel.module.css";
import { hidePanel, openRelay } from "./shell";
import { usePanelShown } from "./shown";
import { Talk } from "./Talk";

const text = t.panel;

export type Route =
  | { page: "home" }
  | { page: "new" }
  /** `unsent` : la demande de départ n'est pas partie, elle attend dans la saisie. */
  | { page: "talk"; server: string; session: string; unsent?: boolean };

export function Panel() {
  return (
    <QueryClientProvider client={client}>
      <Provider delay={450} closeDelay={0}>
        <Root />
      </Provider>
    </QueryClientProvider>
  );
}

/** Échap laisse faire ce qui a déjà une raison de le prendre : menu, liste de commandes, dictée, refus écrit. */
function keeps(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false;
  return (
    // Seulement le refus : dans une réponse libre, Échap écarterait la question.
    (target instanceof HTMLInputElement &&
      target.value !== "" &&
      target.closest("[data-answers] form") !== null) ||
    target.getAttribute("aria-expanded") === "true" ||
    target.closest(`[role=dialog], [role=menu], [role=group][aria-label="${t.voice.title}"]`) !==
      null
  );
}

function Root() {
  const { since, opened } = usePanelShown();
  const shown = since > 0;
  const [route, setRoute] = useState<Route>({ page: "home" });
  const [request, setRequest] = useState("");
  const state = useAppState();
  const servers = state.data?.servers.filter(({ step }) => step === "done") ?? [];
  const ids = servers.map(({ id }) => id).join(" ");

  // Cachée, la page ne relit rien et n'anime rien.
  useEffect(() => {
    focusManager.setFocused(shown);
    doze(!shown);
    document.documentElement.toggleAttribute("data-asleep", !shown);
    if (!shown) return;
    void refreshState();
    void client.invalidateQueries({ queryKey: ["pulse"] });
  }, [shown]);

  // Redemander la liaison fait redire son état, que cette page n'a pas forcément entendu.
  useEffect(() => {
    if (!shown) return;
    for (const server of ids.split(" ").filter(Boolean)) {
      // Un échec arrive aussi par l'état de la liaison, que la page affiche.
      void call("connect", { server }).catch(() => undefined);
    }
  }, [shown, ids]);

  // Refermé depuis l'accueil, ce qui avait fini a été vu.
  const before = useRef(shown);
  useEffect(() => {
    if (before.current && !shown && route.page === "home") {
      void call("seen").catch(() => undefined);
    }
    before.current = shown;
  }, [shown, route.page]);

  const home = useCallback(() => setRoute({ page: "home" }), []);
  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      const command = event.metaKey || event.ctrlKey;
      if (event.key === "Escape" && !keeps(event.target)) {
        event.preventDefault();
        event.stopPropagation();
        if (route.page === "home") hidePanel();
        else home();
        return;
      }
      if (command && (event.key === "[" || event.code === "BracketLeft")) {
        event.preventDefault();
        home();
        return;
      }
      // Les raccourcis de la grande fenêtre ne doivent pas y agir pendant qu'on est ici.
      const shortcut = isAppShortcut(event);
      if (!shortcut) return;
      event.preventDefault();
      if (shortcut === "close") hidePanel();
      else if (shortcut === "session") setRoute({ page: "new" });
      else if (shortcut === "dictate") window.dispatchEvent(new Event("relay:dictate"));
    };
    window.addEventListener("keydown", press, { capture: true });
    return () => window.removeEventListener("keydown", press, { capture: true });
  }, [route.page, home]);

  // Avant la première ouverture, rien n'est affiché ni demandé.
  if (!opened) return null;
  if (state.error) return <FailureNotice failure={state.error} />;
  return (
    <main className={css.panel} data-shown={shown || undefined} aria-label={text.label}>
      {!state.data ? (
        <Loading />
      ) : servers.length === 0 ? (
        <>
          <Head title={text.title} />
          <div className={css.scroll}>
            <Empty
              title={text.noServerTitle}
              action={
                <Button variant="primary" autoFocus onClick={() => openRelay()}>
                  {text.open}
                </Button>
              }
            >
              {text.noServerBody}
            </Empty>
          </div>
        </>
      ) : route.page === "talk" ? (
        <Talk
          key={`${route.server} ${route.session}`}
          servers={servers}
          route={route}
          since={since}
          onBack={home}
        />
      ) : route.page === "new" ? (
        <>
          <Head title={text.new.title} onBack={home} />
          <Fresh
            servers={servers}
            value={request}
            onChange={setRequest}
            onOpen={(server: Server, session: Session, unsent: boolean) => {
              setRequest("");
              setRoute({ page: "talk", server: server.id, session: session.id, unsent });
            }}
          />
        </>
      ) : (
        <>
          <Head title={text.title}>
            <IconButton label={text.open} side="bottom" onClick={() => openRelay()}>
              <ArrowSquareOut size={16} />
            </IconButton>
            <IconButton label={text.add} side="bottom" onClick={() => setRoute({ page: "new" })}>
              <Plus size={16} />
            </IconButton>
          </Head>
          <Home
            servers={servers}
            since={since}
            onNew={() => setRoute({ page: "new" })}
            onTalk={(server, session) => setRoute({ page: "talk", server, session })}
          />
        </>
      )}
    </main>
  );
}

export function Loading() {
  return (
    <div className={css.loading} role="status">
      <Spinner />
      {text.loading}
    </div>
  );
}

export function Head({
  title,
  detail,
  onBack,
  children,
}: {
  title: string;
  detail?: string;
  onBack?: () => void;
  children?: ReactNode;
}) {
  return (
    <header className={css.head}>
      {onBack && (
        <IconButton label={text.back} combo="esc" side="bottom" onClick={onBack}>
          <ArrowLeft size={16} />
        </IconButton>
      )}
      <div>
        <h1>{title}</h1>
        {detail && <p>{detail}</p>}
      </div>
      {children}
    </header>
  );
}
