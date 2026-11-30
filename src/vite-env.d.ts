/// <reference types="vite/client" />

interface ImportMetaEnv {
  readonly VITE_EXAMPLE_MODE?: "test" | "live";
  readonly VITE_EXAMPLE_TEST_URL?: string;
  readonly VITE_EXAMPLE_LIVE_URL?: string;
}
