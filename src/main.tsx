import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource-variable/bricolage-grotesque";
import "@fontsource-variable/inter";
import "@fontsource-variable/jetbrains-mono";
import { App } from "./App";
import { createTauriTransport, isTauri, setTransport } from "./adapters/transport";
import "./styles.css";

function boot() {
  // The desktop app talks to the core through the shell's `core_call` command (src-tauri).
  if (isTauri()) setTransport(createTauriTransport());
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}

boot();
