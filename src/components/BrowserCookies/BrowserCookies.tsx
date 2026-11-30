// Settings section for Video import's browser cookies (ticket #12). Off by default: only when the person turns it
// on does yt-dlp read that browser's cookies (`--cookies-from-browser`), which some Instagram posts need. The
// Settings screen (ticket #5) lists it in SECTIONS.
import { useEffect, useState } from "react";
import type { CookieBrowser, Settings } from "../../contract";
import { useAdapters } from "../../adapters";
import { Switch } from "../../ui/components";

export const BROWSERS: { id: CookieBrowser; label: string }[] = [
  { id: "chrome", label: "Chrome" },
  { id: "safari", label: "Safari" },
  { id: "firefox", label: "Firefox" },
  { id: "edge", label: "Edge" },
  { id: "brave", label: "Brave" },
];

export function BrowserCookies({ value, onSaved }: { value: CookieBrowser | null; onSaved?: (s: Settings) => void }) {
  const { settings } = useAdapters();
  const [browser, setBrowser] = useState<CookieBrowser | null>(value);
  // The last browser picked, kept while the switch is off so turning it back on keeps the choice.
  const [pick, setPick] = useState<CookieBrowser>(value ?? "chrome");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    setBrowser(value);
    if (value) setPick(value);
  }, [value]);

  async function save(next: CookieBrowser | null) {
    setBusy(true);
    setError(null);
    try {
      const s = await settings.update({ cookieBrowser: next });
      setBrowser(s.cookieBrowser);
      onSaved?.(s);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="settings-section" aria-labelledby="settings-cookies">
      <h2 id="settings-cookies">Video import</h2>
      <div className="settings-row">
        <div className="settings-row__value">
          <strong>Use my browser's cookies</strong>
          <span className="text-14 muted">
            Some Instagram posts only download when you're signed in. When this is on, HelloFork lets yt-dlp read the cookies of the
            browser you pick, on this computer, only to fetch the video. Off by default.
          </span>
        </div>
        <Switch checked={browser !== null} label="Use my browser's cookies" onChange={(on) => void (busy ? null : save(on ? pick : null))} />
      </div>
      {browser !== null ? (
        <div className="settings-row">
          <label className="settings-row__value" htmlFor="settings-cookie-browser">
            <strong>Browser</strong>
          </label>
          <select
            id="settings-cookie-browser"
            value={browser}
            disabled={busy}
            onChange={(e) => {
              const b = e.target.value as CookieBrowser;
              setPick(b);
              void save(b);
            }}
          >
            {BROWSERS.map((b) => (
              <option key={b.id} value={b.id}>
                {b.label}
              </option>
            ))}
          </select>
        </div>
      ) : null}
      {error ? (
        <p className="text-14" role="alert" style={{ color: "var(--hf-red)" }}>
          {error}
        </p>
      ) : null}
    </section>
  );
}
