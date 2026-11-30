import type { CoreMethod, Transport } from "../../contract";
import { createHttpTransport } from "./http";
import { createTauriTransport } from "./tauri";

export { createHttpTransport } from "./http";
export { createTauriTransport } from "./tauri";
export { toCoreError } from "./errors";

const TOKEN_KEY = "hellofork.token";

/** True inside the Tauri desktop app. */
export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** The pairing token from the QR code's URL (`?token=`), kept for the tab's life. */
export function pairingToken(): string | null {
  try {
    const fromUrl = new URLSearchParams(location.search).get("token");
    if (fromUrl) sessionStorage.setItem(TOKEN_KEY, fromUrl);
    return fromUrl ?? sessionStorage.getItem(TOKEN_KEY);
  } catch {
    return null;
  }
}

let current: Transport | null = null;

function pick(): Transport {
  current ??= isTauri() ? createTauriTransport() : createHttpTransport({ token: pairingToken() });
  return current;
}

/** The transport the real adapters use, chosen on first call (never at import, so tests and builds need nothing). */
export const transport: Transport = {
  call: <T>(method: CoreMethod, args?: Record<string, unknown>) => pick().call<T>(method, args),
  fileUrl: (path: string) => pick().fileUrl(path),
};

/** Tests only: force a transport, or reset to auto with null. */
export function setTransport(t: Transport | null) {
  current = t;
}
