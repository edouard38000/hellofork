import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

// Node's env without pulling in @types/node for one variable.
const env = (globalThis as { process?: { env: Record<string, string | undefined> } }).process?.env ?? {};

export default defineConfig({
  plugins: [react()],
  // `pnpm tauri dev` runs `pnpm dev` inside the desktop shell (it sets TAURI_ENV_*): no browser tab, and the Rust
  // build output stays out of Vite's watcher.
  clearScreen: false,
  server: {
    open: !env.TAURI_ENV_PLATFORM,
    watch: { ignored: ["**/target/**", "**/src-tauri/**"] },
  },
  test: {
    environment: "jsdom",
    globals: true,
    setupFiles: ["./src/test-setup.ts"],
    // Room for a few of src/test-setup.ts's 5 s waits in one test under a loaded full run (#138).
    testTimeout: 15000,
    // A test reads a stylesheet's text with `?raw` (the quick view's title contrast, ticket #104); other CSS stays
    // out of the tests.
    css: { include: [/\.css\?raw$/] },
  },
});
