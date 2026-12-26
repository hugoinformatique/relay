import { QueryClientProvider } from "@tanstack/react-query";
import { useCallback, useEffect, useState } from "react";
import { useNews } from "@/features/news/useNews";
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
    void transport().then((app) => {
      // Une session choisie dans la barre de menus peut vivre sur un autre serveur.
      stop = app.onEvent((event) => {
        if (event.type !== "open" || event.server === shown) return;
        reveal(event.server, { kind: "session", id: event.session });
        choose(event.server);
      });
    });
    return () => stop?.();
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
