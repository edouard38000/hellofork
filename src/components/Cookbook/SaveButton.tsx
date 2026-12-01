// The Save button (ticket #108): puts a Recipe in the Cookbook, or takes it out. On the Menu quick view and the
// Recipe page. It reads the Recipe's Cookbook status itself, so it can sit on any screen.
import { useEffect, useState } from "react";
import type { CookbookStatus, RecipeId } from "../../contract";
import { useAdapters } from "../../adapters";
import { Icon } from "../../ui/Icon";
import "./cookbook.css";

export function SaveButton({ recipeId, className = "btn btn--ghost" }: { recipeId: RecipeId; className?: string }) {
  const { cookbook } = useAdapters();
  const [status, setStatus] = useState<CookbookStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    setStatus(null);
    cookbook.get(recipeId).then(
      (s) => live && setStatus(s),
      () => live && setStatus({ recipeId, source: null, savedAt: null, rating: null }),
    );
    return () => {
      live = false;
    };
  }, [cookbook, recipeId]);

  const saved = status?.source != null;
  const toggle = async () => {
    setBusy(true);
    setError(null);
    try {
      setStatus(await (saved ? cookbook.unsave(recipeId) : cookbook.save(recipeId)));
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <button
        type="button"
        className={`${className} save-btn${saved ? " save-btn--on" : ""}`}
        aria-pressed={saved}
        disabled={busy || status === null}
        onClick={toggle}
        title={saved ? "In your Cookbook: press to take it out" : "Keep this recipe in your Cookbook"}
      >
        <Icon name="bookmark" size={18} /> {saved ? "Saved" : "Save"}
      </button>
      {error ? (
        <p className="notice notice--danger" role="alert">
          {error}
        </p>
      ) : null}
    </>
  );
}
