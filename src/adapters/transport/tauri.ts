import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import type { CoreMethod, Transport } from "../../contract";
import { toCoreError } from "./errors";

/**
 * The desktop app: one Tauri command, `core_call { method, args }`, forwards to `Core::call` (ticket #4 registers
 * it). Data-folder files load through Tauri's asset protocol; ticket #4 passes the core's data folder as `dataDir`
 * (with `setTransport`) once the shell knows it.
 */
export function createTauriTransport({ dataDir = "" }: { dataDir?: string } = {}): Transport {
  return {
    async call<T>(method: CoreMethod, args?: Record<string, unknown>): Promise<T> {
      try {
        return await invoke<T>("core_call", { method, args: args ?? null });
      } catch (e) {
        throw toCoreError(e);
      }
    },
    fileUrl(path: string): string {
      return convertFileSrc(dataDir ? `${dataDir.replace(/\/$/, "")}/${path}` : path);
    },
  };
}
