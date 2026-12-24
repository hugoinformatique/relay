import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./app/App";
import { listen } from "./lib/server";
import "./styles/tokens.css";
import "./styles/base.css";

const root = document.getElementById("root");
if (root) {
  void listen();
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
