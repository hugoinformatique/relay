import { QueryClientProvider } from "@tanstack/react-query";
import { useCallback, useEffect, useState } from "react";
import { useNews } from "@/features/news/useNews";
import { addDraft } from "@/features/chat/Composer";
import { Setup } from "@/features/setup/Setup";
import { client, refreshState, useAppState } from "@/lib/server";
import { transport } from "@/lib/transport";
import { FailureNotice, Provider } from "@/ui";
import { reveal } from "./layout";
import { Shell } from "./Shell";

const CHOSEN = "relay:server";

export function App() {
  return (
    <QueryClientProvider client={client}>
      <Provider delay={450} closeDelay={0}>
        <Root />
      </Provider>
    </QueryClientProvider>
  );
}

function Root() {
  const state = useAppState();
  const news = useNews(state.data);
  const [chosen, setChosen] = useState(() => localStorage.getItem(CHOSEN));
  const [adding, setAdding] = useState(false);
  // Le dernier écran de la configuration reste affiché après sa dernière étape.
  const [settingUp, setSettingUp] = useState<string>();
  const choose = useCallback((id: string) => {
    localStorage.setItem(CHOSEN, id);
    setChosen(id);
    setAdding(false);
  }, []);

  const servers = state.data?.servers ?? [];
  const ready = servers.filter(({ step }) => step === "done");
  const server = adding
    ? undefined
    : (servers.find(({ id }) => id === chosen) ?? ready[0] ?? servers[0]);
  const shown = server?.id;
  useEffect(() => {
    let stop: (() => void) | undefined;
    let gone = false;
    void transport().then((app) => {
      if (gone) return;
      // Une session choisie dans la barre de menus peut vivre sur un autre serveur.
      stop = app.onEvent((event) => {
        if (event.type !== "open") return;
        // Ce qui s'écrivait dans le panneau rejoint la saisie d'ici, sans rien y écraser.
        if (event.draft) addDraft(event.session, event.draft);
        if (event.server === shown) return;
        reveal(event.server, { kind: "session", id: event.session }, event.mode);
        choose(event.server);
      });
    });
    return () => {
      gone = true;
      stop?.();
    };
  }, [shown, choose]);

  if (state.error) return <FailureNotice failure={state.error} />;
  if (!state.data) return null;
  if (server?.step !== "done" || settingUp === server.id) {
    if (server && settingUp !== server.id) setSettingUp(server.id);
    const back = ready.find(({ id }) => id === chosen && id !== shown) ?? ready[0];
    return (
      <Setup
        server={server}
        back={back && back.id !== shown ? back.name : undefined}
        onBack={() => back && choose(back.id)}
        onLogin={choose}
        onDone={() => void refreshState().then(() => setSettingUp(undefined))}
      />
    );
  }
  return (
    <Shell
      key={server.id}
      server={server}
      servers={servers}
      news={news}
      onServer={choose}
      onAddServer={() => setAdding(true)}
    />
  );
}
