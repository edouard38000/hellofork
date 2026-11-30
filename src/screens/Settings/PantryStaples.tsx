// Settings section for the person's Pantry staples (ticket #56, PARITY HK-42): the ingredient names left out of the
// Order by default. Add, remove and reset go through settings.update({ staples }); the core builds the Box from the
// saved list, so the Box shows the change the next time it opens.
import { useEffect, useState, type FormEvent } from "react";
import type { Settings } from "../../contract";
import { useAdapters } from "../../adapters";
import { Icon } from "../../ui/Icon";
import "./settings.css";

/** The list Settings start with: the same as `DEFAULT_STAPLES` in crates/hellofork-core/src/store.rs. */
export const DEFAULT_PANTRY_STAPLES = ["salt", "black pepper", "olive oil", "vegetable oil", "sugar", "all-purpose flour"];

const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();

export function PantryStaples({ staples, onSaved }: { staples: string[]; onSaved: (s: Settings) => void }) {
  const { settings } = useAdapters();
  const [list, setList] = useState(staples);
  useEffect(() => setList(staples), [staples]);
  const [draft, setDraft] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function save(next: string[]) {
    setBusy(true);
    setError(null);
    try {
      const saved = await settings.update({ staples: next });
      setList(saved.staples);
      onSaved(saved);
      return true;
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      return false;
    } finally {
      setBusy(false);
    }
  }

  async function add(e: FormEvent) {
    e.preventDefault();
    const name = draft.trim();
    if (!name) return;
    if (list.some((s) => same(s, name))) {
      setDraft("");
      return;
    }
    if (await save([...list, name])) setDraft("");
  }

  const isDefault = list.length === DEFAULT_PANTRY_STAPLES.length && list.every((s, i) => s === DEFAULT_PANTRY_STAPLES[i]);

  return (
    <section className="settings-section" aria-labelledby="settings-staples">
      <h2 id="settings-staples">Pantry staples</h2>
      <p className="text-14 muted">Things you always have at home. The Box puts them in your Pantry and leaves them out of the Order.</p>
      {list.length ? (
        <ul className="chips staples" aria-label="Your Pantry staples">
          {list.map((s, i) => (
            <li key={`${i}-${s}`} className="chip">
              {s}
              <button type="button" className="btn btn--ghost staples__remove" onClick={() => void save(list.filter((_, j) => j !== i))} disabled={busy} aria-label={`Remove ${s}`}>
                <Icon name="close" size={16} />
              </button>
            </li>
          ))}
        </ul>
      ) : (
        <p className="muted">No Pantry staples: everything goes in the Order.</p>
      )}
      <form className="settings-row staples__add" onSubmit={add}>
        <label className="field">
          <span className="visually-hidden">Add a Pantry staple</span>
          <input type="text" autoComplete="off" placeholder="e.g. soy sauce" value={draft} onChange={(e) => setDraft(e.target.value)} />
        </label>
        <button type="submit" className="btn btn--secondary" disabled={busy || !draft.trim()}>
          <Icon name="plus" size={18} /> Add
        </button>
        <button type="button" className="btn btn--ghost" onClick={() => void save(DEFAULT_PANTRY_STAPLES)} disabled={busy || isDefault}>
          Reset to defaults
        </button>
      </form>
      {error ? (
        <p className="text-14" role="alert">
          {error}
        </p>
      ) : null}
    </section>
  );
}
