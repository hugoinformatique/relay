import { QueryClientProvider } from "@tanstack/react-query";
import { useState } from "react";
import { Setup } from "@/features/setup/Setup";
import { client, refreshState, useAppState } from "@/lib/server";
import { FailureNotice, Provider } from "@/ui";
import { Shell } from "./Shell";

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
  const [settingUp, setSettingUp] = useState(false);
  if (state.error) return <FailureNotice failure={state.error} />;
  if (!state.data) return null;
  const server = state.data.servers[0];
  if (settingUp || server?.step !== "done") {
    if (!settingUp) setSettingUp(true);
    return (
      <Setup server={server} onDone={() => void refreshState().then(() => setSettingUp(false))} />
    );
  }
  return <Shell key={server.id} server={server} />;
}
