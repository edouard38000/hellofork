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

let phoneOverride: boolean | null = null;

/** True on the Phone companion: a browser that opened HelloFork through the QR code (it carries the pairing
 *  token). The phone shows Menu, recipe, cook mode and the Box checklist only; the rest stays on the computer. */
export function isPhone(): boolean {
  return phoneOverride ?? (!isTauri() && pairingToken() !== null);
}

/** Tests only: force phone mode on or off, or back to auto with null. */
export function setPhone(on: boolean | null) {
  phoneOverride = on;
}

let current: Transport | null = null;

// The desktop app talks to the core through the shell's `core_call` command (src-tauri); the phone over HTTP.
function pick(): Transport {
  current ??= isTauri() ? createTauriTransport() : createHttpTransport({ token: pairingToken() });
  return current;
}

/** The transport the real adapters use, chosen on first call (never at import, so tests and builds need nothing). */
export const transport: Transport = {
  call: <T>(method: CoreMethod, args?: Record<string, unknown>) => pick().call<T>(method, args),
};

/** Tests only: force a transport, or reset to auto with null. */
export function setTransport(t: Transport | null) {
  current = t;
}
