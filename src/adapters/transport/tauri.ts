import { invoke } from "@tauri-apps/api/core";
import type { CoreMethod, Transport } from "../../contract";
import { toCoreError } from "./errors";

/**
 * The desktop app: one Tauri command, `core_call { method, args }`, forwards to `Core::call` (ticket #4 registers
 * it).
 */
export function createTauriTransport(): Transport {
  return {
    async call<T>(method: CoreMethod, args?: Record<string, unknown>): Promise<T> {
      try {
        return await invoke<T>("core_call", { method, args: args ?? null });
      } catch (e) {
        throw toCoreError(e);
      }
    },
  };
}
