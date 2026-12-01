// "Put it on a week" (ticket #108): the sheet the Cookbook and the Recipe page's Similar recipes row (#110) open to
// put a written Recipe on this week's or a coming week's Menu and pick it (`cookbook.putOnWeek`), within the Plan's
// recipes per week; a full Box offers a swap.
import { useState } from "react";
import type { AddToBox, RecipeCard, RecipeId, WeekSummary } from "../../contract";
import { useAdapters } from "../../adapters";
import { Icon } from "../../ui/Icon";
import { Sheet } from "../../ui/Sheet";
import { Spinner } from "../../ui/components";
import "./put-on-week.css";

/** The Menu tab names: "This week", "Next week", "In 2 weeks". */
export function whenLabel(w: WeekSummary, i: number): string {
  if (w.kind === "current") return "This week";
  return i <= 1 ? "Next week" : `In ${i} weeks`;
}

/** The sheet behind "Put on a week": this week and the coming ones; a full Box offers a swap. */
export function PutOnWeekSheet({
  card,
  weeks,
  weeksError,
  onClose,
  onDone,
}: {
  card: RecipeCard;
  /** This week and the coming ones; null while they load. */
  weeks: WeekSummary[] | null;
  weeksError: string | null;
  onClose: () => void;
  onDone: (week: WeekSummary) => void;
}) {
  const { cookbook } = useAdapters();
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [full, setFull] = useState<{ week: WeekSummary; answer: AddToBox } | null>(null);

  async function put(week: WeekSummary, swapOut: RecipeId | null) {
    setBusy(week.id);
    setError(null);
    try {
      const answer = await cookbook.putOnWeek(card.id, week.id, swapOut);
      if (answer.outcome === "full") {
        setFull({ week, answer });
        setBusy(null);
      } else onDone(week);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setBusy(null);
    }
  }

  const picked = full ? full.answer.menu.picks.map((id) => full.answer.menu.cards.find((c) => c.id === id)).filter((c) => c !== undefined) : [];
  return (
    <Sheet label={`Put ${card.title} on a week`} onClose={onClose}>
      <div className="cbput">
        {full ? (
          <>
            <h2 className="cbput__title">Your Box is full</h2>
            <p className="cbput__sub">
              Your plan has {full.answer.menu.pickLimit} recipes a week and {full.week.label} already holds them. Swap one out to make room; it stays on the Menu.
            </p>
            <ul className="cbput__list" aria-label="Recipes in your Box">
              {picked.map((c) => (
                <li key={c.id} className="cbput__row">
                  <strong>{c.title}</strong>
                  <button type="button" className="btn btn--secondary" disabled={busy !== null} onClick={() => void put(full.week, c.id)} aria-label={`Swap out ${c.title}`}>
                    Swap out
                  </button>
                </li>
              ))}
            </ul>
            <button type="button" className="btn btn--ghost" disabled={busy !== null} onClick={onClose}>
              Keep my Box as it is
            </button>
          </>
        ) : (
          <>
            <h2 className="cbput__title">Put it on a week</h2>
            <p className="cbput__sub">{card.title} goes on that week's Menu and into its Box.</p>
            {weeksError ? (
              <p className="cbput__error" role="alert">
                {weeksError}
              </p>
            ) : null}
            {!weeks && !weeksError ? <Spinner /> : null}
            <div className="cbput__weeks" role="group" aria-label="Weeks">
              {(weeks ?? []).map((w, i) => (
                <button key={w.id} type="button" className="btn btn--secondary cbput__week" disabled={busy !== null} onClick={() => void put(w, null)} aria-label={`Put on ${whenLabel(w, i)}, ${w.label}`}>
                  <span className="cbput__when">{whenLabel(w, i)}</span>
                  <span className="cbput__dates">{w.label}</span>
                  {busy === w.id ? <Spinner /> : <Icon name="chevron" size={18} />}
                </button>
              ))}
            </div>
          </>
        )}
        {error ? (
          <p className="cbput__error" role="alert">
            {error}
          </p>
        ) : null}
      </div>
    </Sheet>
  );
}
