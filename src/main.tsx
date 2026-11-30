import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import "@fontsource-variable/bricolage-grotesque";
import "@fontsource/roboto/400.css";
import "@fontsource/roboto/500.css";
import "@fontsource/roboto/700.css";
import { App } from "./App";
import { createTauriTransport, isTauri, setTransport } from "./adapters/transport";
import "./styles.css";

async function boot() {
  // The desktop app: the shell (src-tauri) tells the tauri transport where the core's data folder is, so
  // `fileUrl` can load data-folder files (dish photos) through Tauri's asset protocol.
  if (isTauri()) {
    let dataDir = "";
    try {
      dataDir = await invoke<string>("data_dir");
    } catch {
      // Calls still work without it; only data-folder files (photos) won't load.
    }
    setTransport(createTauriTransport({ dataDir }));
  }
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}

void boot();
