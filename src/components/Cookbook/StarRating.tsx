// The person's Rating of a Recipe, 1 to 5 stars (ticket #108): on Cook's "Enjoy your…" screen, the Recipe page and
// Past weeks. Pressing a star rates at once; pressing the current one again leaves it. New Menus never bring back
// a dish rated 1 or 2, and the Agent's Menu prompt hears the high and low ones.
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { STARS, type CookbookStatus, type RecipeId, type Stars } from "../../contract";
import { useAdapters } from "../../adapters";
import { Icon } from "../../ui/Icon";
import "./cookbook.css";

/** Told to every StarRating on the page when one rates, so the same dish twice on a screen (Past weeks) agrees. */
const RATED = "hellofork:rated";

export function StarRating({
  recipeId,
  title,
  initial,
  size = 22,
  onRated,
}: {
  recipeId: RecipeId;
  /** The dish, for the screen reader's "Rate Honey Garlic Chicken". */
  title: string;
  /** Known already (the Cookbook list): skips reading it. */
  initial?: Stars | null;
  size?: number;
  /** Told after each Rating is saved (the Cookbook keeps its list and its Rated filter in step). */
  onRated?: (status: CookbookStatus) => void;
}) {
  const { cookbook, recipe } = useAdapters();
  const [rating, setRating] = useState<Stars | null>(initial ?? null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const group = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (initial !== undefined) {
      setRating(initial);
      return;
    }
    let live = true;
    cookbook.get(recipeId).then(
      (s) => live && setRating(s.rating),
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [cookbook, recipeId, initial]);

  useEffect(() => {
    const onRated = (e: Event) => {
      const s = (e as CustomEvent<CookbookStatus>).detail;
      if (s.recipeId === recipeId) setRating(s.rating);
    };
    window.addEventListener(RATED, onRated);
    return () => window.removeEventListener(RATED, onRated);
  }, [recipeId]);

  const rate = async (stars: Stars) => {
    if (stars === rating) return;
    setBusy(true);
    setError(null);
    try {
      const status = await recipe.rate(recipeId, stars);
      setRating(status.rating);
      window.dispatchEvent(new CustomEvent(RATED, { detail: status }));
      onRated?.(status);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  // A radio group: one Tab stop (the checked star, else the first); the arrow keys move along it and rate.
  const focusable = rating ?? 1;
  const onKey = (e: KeyboardEvent<HTMLButtonElement>, n: Stars) => {
    const step = e.key === "ArrowRight" || e.key === "ArrowUp" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowDown" ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const next = Math.min(5, Math.max(1, n + step)) as Stars;
    group.current?.querySelectorAll<HTMLButtonElement>("button")[next - 1]?.focus();
    void rate(next);
  };

  return (
    <div className="stars-wrap">
      <div className="stars" role="radiogroup" aria-label={`Rate ${title}`} ref={group}>
        {STARS.map((n) => (
          <button
            key={n}
            type="button"
            role="radio"
            aria-checked={rating === n}
            aria-label={`${n} star${n === 1 ? "" : "s"}`}
            className={`stars__star${rating !== null && n <= rating ? " stars__star--on" : ""}`}
            aria-disabled={busy || undefined}
            tabIndex={n === focusable ? 0 : -1}
            onClick={() => !busy && rate(n)}
            onKeyDown={(e) => onKey(e, n)}
          >
            <Icon name="star" size={size} />
          </button>
        ))}
      </div>
      {error ? (
        <p className="notice notice--danger" role="alert">
          {error}
        </p>
      ) : null}
    </div>
  );
}
