import { getCurrentWindow } from "@tauri-apps/api/window";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./app/App";
import { Panel } from "./features/panel/Panel";
import { watchPanel } from "./features/panel/shown";
import { listen } from "./lib/server";
import "./styles/tokens.css";
import "./styles/base.css";

// La même page sert les deux fenêtres : le nom de la fenêtre dit laquelle montrer.
const panel = __BRIDGE__
  ? new URLSearchParams(location.search).get("window") === "panel"
  : getCurrentWindow().label === "panel";

const root = document.getElementById("root");
if (root) {
  void listen();
  if (panel) {
    document.documentElement.dataset.window = "panel";
    watchPanel();
  }
  createRoot(root).render(<StrictMode>{panel ? <Panel /> : <App />}</StrictMode>);
}
