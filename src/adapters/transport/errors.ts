import type { ErrorCode } from "../../contract";
import { CoreError } from "../../contract";

const CODES = new Set<ErrorCode>(["not_built_yet", "unknown_method", "invalid_args", "not_found", "invalid", "agent_not_installed", "agent_not_signed_in", "agent_failed", "upstream", "unauthorized", "internal"]);

/** Whatever a transport caught, as a CoreError: the core's `{ code, message }` when it is one. */
export function toCoreError(e: unknown, status?: number): CoreError {
  if (e instanceof CoreError) return e;
  if (e && typeof e === "object" && "code" in e && "message" in e) {
    const { code, message } = e as { code: unknown; message: unknown };
    if (typeof code === "string" && CODES.has(code as ErrorCode)) return new CoreError(code as ErrorCode, String(message));
  }
  if (status === 401 || status === 403) return new CoreError("unauthorized", "This phone is not paired: scan the QR code again.");
  const message = e instanceof Error ? e.message : typeof e === "string" && e ? e : `request failed${status ? ` (${status})` : ""}`;
  return new CoreError("internal", message);
}
