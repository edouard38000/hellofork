// Settings section for the person's own Pexels key (ticket #6). Write-only: the key goes in through
// settings.setPexelsKey and never comes back; the section only knows whether one is saved.
// The Settings screen (ticket #5) renders <PexelsKey keySet={settings.pexelsKeySet} onSaved={setSettings} />.
import { useEffect, useState, type FormEvent } from "react";
import type { Settings } from "../../contract";
import { useAdapters } from "../../adapters";
import { Icon } from "../../ui/Icon";
import "./PexelsKey.css";

export const PEXELS_KEY_PAGE = "https://www.pexels.com/api/";

export function PexelsKey({ keySet, onSaved }: { keySet: boolean; onSaved?: (s: Settings) => void }) {
  const { settings } = useAdapters();
  const [saved, setSaved] = useState(keySet);
  // The Settings screen may pass the saved state once its settings.get resolves.
  useEffect(() => setSaved(keySet), [keySet]);
  const [draft, setDraft] = useState("");
  const [busy, setBusy] = useState(false);

  async function save(key: string | null) {
    setBusy(true);
    try {
      const next = await settings.setPexelsKey(key);
      setSaved(next.pexelsKeySet);
      setDraft("");
      onSaved?.(next);
    } finally {
      setBusy(false);
    }
  }

  function submit(e: FormEvent) {
    e.preventDefault();
    if (draft.trim()) void save(draft.trim());
  }

  return (
    <section className="pexels-key card" aria-labelledby="pexels-key-title">
      <div className="pexels-key__head">
        <h2 id="pexels-key-title">Dish photos</h2>
        {saved ? (
          <span className="badge badge--green">
            <Icon name="check" size={16} /> Pexels key saved
          </span>
        ) : (
          <span className="badge">Using Openverse</span>
        )}
      </div>
      <p className="pexels-key__lead">
        Recipe cards get their photos from Openverse for free. Add your own free Pexels key for sharper, more appetising
        photos. It stays on this computer.
      </p>
      <form className="pexels-key__form" onSubmit={submit}>
        <label className="field">
          <span className="visually-hidden">Pexels API key</span>
          <input
            type="password"
            autoComplete="off"
            spellCheck={false}
            placeholder={saved ? "Paste a new key to replace it" : "Paste your Pexels API key"}
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
          />
        </label>
        <button type="submit" className="btn btn--primary" disabled={busy || !draft.trim()}>
          Save key
        </button>
      </form>
      <div className="pexels-key__actions">
        <button type="button" className="btn btn--ghost" onClick={() => void settings.openExternal(PEXELS_KEY_PAGE)}>
          <Icon name="external" size={18} /> Get a free key at pexels.com
        </button>
        {saved ? (
          <button type="button" className="btn btn--ghost" disabled={busy} onClick={() => void save(null)}>
            <Icon name="close" size={18} /> Remove key
          </button>
        ) : null}
      </div>
    </section>
  );
}
