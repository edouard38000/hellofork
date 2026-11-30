import type { CoreMethod, Transport } from "../../contract";
import { CoreError } from "../../contract";
import { toCoreError } from "./errors";

/**
 * The phone: the Phone companion (ticket #13) serves the app and answers `POST /api/<method>` with the JSON
 * arguments as the body, the pairing token as `Authorization: Bearer <token>`. Errors come back as
 * `{ code, message }` with a 4xx/5xx status. Data-folder files are served at `/files/<path>?token=<token>`
 * (an <img> can't send headers).
 */
export function createHttpTransport({ baseUrl = "", token }: { baseUrl?: string; token: string | null }): Transport {
  const base = baseUrl.replace(/\/$/, "");
  return {
    async call<T>(method: CoreMethod, args?: Record<string, unknown>): Promise<T> {
      let res: Response;
      try {
        res = await fetch(`${base}/api/${method}`, {
          method: "POST",
          headers: { "Content-Type": "application/json", ...(token ? { Authorization: `Bearer ${token}` } : {}) },
          body: JSON.stringify(args ?? {}),
        });
      } catch (e) {
        throw new CoreError("upstream", `HelloFork on your computer is not reachable (${e instanceof Error ? e.message : String(e)})`);
      }
      const text = await res.text();
      let body: unknown = null;
      try {
        body = text ? JSON.parse(text) : null;
      } catch {
        body = text;
      }
      if (!res.ok) throw toCoreError(body, res.status);
      return body as T;
    },
    fileUrl(path: string): string {
      const q = token ? `?token=${encodeURIComponent(token)}` : "";
      return `${base}/files/${path.split("/").map(encodeURIComponent).join("/")}${q}`;
    },
  };
}
