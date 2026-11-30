// Reads an adapter's settings from env vars (.env, git-ignored; every variable listed in .env.example).
//
//   VITE_<SERVICE>_MODE       "test" (default) or "live". Test = the service's sandbox: no money, no real customers.
//   VITE_<SERVICE>_TEST_URL   base URL of the sandbox / test mode
//   VITE_<SERVICE>_LIVE_URL   base URL of the live service
//
// VITE_ vars ship to the browser. Secret keys never get the VITE_ prefix: they stay server-side (see README.md).

export type Env = Record<string, string | boolean | undefined>;
export type ServiceMode = "test" | "live";

function prefix(service: string): string {
  return `VITE_${service.toUpperCase().replace(/[^A-Z0-9]/g, "_")}`;
}

export function serviceMode(service: string, env: Env = import.meta.env): ServiceMode {
  return env[`${prefix(service)}_MODE`] === "live" ? "live" : "test";
}

export function serviceBaseUrl(service: string, env: Env = import.meta.env): string {
  const mode = serviceMode(service, env);
  const key = `${prefix(service)}_${mode.toUpperCase()}_URL`;
  const url = env[key];
  if (typeof url !== "string" || url === "") {
    throw new Error(`${service}: ${key} is not set. Copy .env.example to .env and fill it (docs/BUILD-ON-TOP.md).`);
  }
  return url.replace(/\/$/, "");
}
