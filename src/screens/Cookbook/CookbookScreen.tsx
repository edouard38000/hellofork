// Cookbook (ticket #108): the Recipes the person keeps. Saved from the Menu quick view or the Recipe page, and every
// Video import. Filters (all, saved, imported, rated) and a search over title, subtitle and main protein. From a
// card: open it, cook it, or put it on a week's Menu and pick it (within the Plan's recipes per week, with the same
// "Your Box is full" swap as Video import). Unsaving keeps the Rating.
import { useCallback, useMemo, useState } from "react";
import type { AddToBox, CookbookEntry, RecipeId, Stars, WeekSummary } from "../../contract";
import { useAdapters } from "../../adapters";
import { StarRating } from "../../components/Cookbook/StarRating";
import { minutesLabel } from "../../lib/format";
import { href } from "../../lib/router";
import { Icon } from "../../ui/Icon";
import { Sheet } from "../../ui/Sheet";
import { ErrorState, Spinner, useAsync } from "../../ui/components";
import { DishPicture } from "../../ui/pictures";
import "./cookbook.css";

export type CookbookFilter = "all" | "saved" | "imported" | "rated";

const FILTERS: { id: CookbookFilter; label: string }[] = [
  { id: "all", label: "All" },
  { id: "saved", label: "Saved" },
  { id: "imported", label: "Imported" },
  { id: "rated", label: "Rated" },
];

/** The entries a filter and a search keep, in the Cookbook's order (newest first). */
export function filterEntries(entries: CookbookEntry[], filter: CookbookFilter, query: string): CookbookEntry[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return entries.filter((e) => {
    if (filter === "saved" && e.source !== "saved") return false;
    if (filter === "imported" && e.source !== "imported") return false;
    if (filter === "rated" && e.rating === null) return false;
    const text = `${e.card.title} ${e.card.subtitle} ${e.card.mainProtein}`.toLowerCase();
    return words.every((w) => text.includes(w));
  });
}

function whenLabel(w: WeekSummary, i: number): string {
  if (w.kind === "current") return "This week";
  return i <= 1 ? "Next week" : `In ${i} weeks`;
}

function CookbookCard({
  entry,
  onPut,
  onUnsave,
  onRated,
}: {
  entry: CookbookEntry;
  onPut: () => void;
  onUnsave: () => Promise<void>;
  onRated: (stars: Stars | null) => void;
}) {
  const { card } = entry;
  const ready = card.recipeStatus === "ready";
  const [busy, setBusy] = useState(false);
  const meta = [minutesLabel(card.totalMinutes), `${card.calories} cal`].join(" · ");
  return (
    <article className="cbcard" aria-label={card.title}>
      <a className="cbcard__link" href={href({ screen: "recipe", id: card.id })}>
        <div className="cbcard__media">
          <DishPicture picture={card.picture} alt={card.title} className="cbcard__picture" />
          <span className="cbcard__source">{entry.source === "imported" ? "From a video" : "Saved"}</span>
        </div>
        <div className="cbcard__body">
          <h3 className="cbcard__title">{card.title}</h3>
          <p className="cbcard__sub">{card.subtitle}</p>
          <span className="cbcard__meta">{meta}</span>
        </div>
      </a>
      <div className="cbcard__foot">
        <StarRating recipeId={card.id} title={card.title} initial={entry.rating} size={20} onRated={(s) => onRated(s.rating)} />
        {ready ? null : <p className="cbcard__note">Its recipe isn't written yet: open it to have your Agent write it.</p>}
        <div className="cbcard__actions">
          <a className={`btn btn--secondary${ready ? "" : " btn--disabled"}`} href={ready ? href({ screen: "cook", id: card.id }) : undefined} aria-disabled={!ready} aria-label={`Cook ${card.title}`}>
            Cook
          </a>
          <button type="button" className="btn btn--secondary" disabled={!ready} onClick={onPut} aria-label={`Put ${card.title} on a week`}>
            <Icon name="plus" size={18} /> Put on a week
          </button>
          <button
            type="button"
            className="btn btn--ghost"
            disabled={busy}
            aria-label={`Unsave ${card.title}`}
            onClick={() => {
              setBusy(true);
              void onUnsave().finally(() => setBusy(false));
            }}
          >
            Unsave
          </button>
        </div>
      </div>
    </article>
  );
}

/** The sheet behind "Put on a week": this week and the coming ones; a full Box offers a swap. */
function PutSheet({
  entry,
  weeks,
  weeksError,
  onClose,
  onDone,
}: {
  entry: CookbookEntry;
  /** null while the weeks load. */
  weeks: WeekSummary[] | null;
  weeksError: string | null;
  onClose: () => void;
  onDone: (week: WeekSummary) => void;
}) {
  const { cookbook } = useAdapters();
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [full, setFull] = useState<{ week: WeekSummary; answer: AddToBox } | null>(null);
  const { card } = entry;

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

export function CookbookScreen() {
  const { cookbook, menu } = useAdapters();
  const list = useAsync(() => cookbook.list(), [cookbook]);
  const weeks = useAsync(async () => (await menu.listWeeks()).filter((w) => w.kind !== "past"), [menu]);
  const [filter, setFilter] = useState<CookbookFilter>("all");
  const [query, setQuery] = useState("");
  const [putting, setPutting] = useState<CookbookEntry | null>(null);
  const [done, setDone] = useState<{ title: string; week: WeekSummary } | null>(null);
  const [error, setError] = useState<string | null>(null);
  // Changes made on this screen since the list loaded: Ratings given and entries unsaved. Kept apart from the
  // loaded list so quick changes in a row never undo one another.
  const [rated, setRated] = useState<ReadonlyMap<RecipeId, Stars | null>>(new Map());
  const [unsaved, setUnsaved] = useState<ReadonlySet<RecipeId>>(new Set());
  const close = useCallback(() => setPutting(null), []);

  const entries = useMemo(
    () =>
      (list.data ?? [])
        .filter((e) => !unsaved.has(e.card.id))
        .map((e) => (rated.has(e.card.id) ? { ...e, rating: rated.get(e.card.id) ?? null } : e)),
    [list.data, rated, unsaved],
  );
  const shown = useMemo(() => filterEntries(entries, filter, query), [entries, filter, query]);

  const unsave = async (entry: CookbookEntry) => {
    setError(null);
    try {
      await cookbook.unsave(entry.card.id);
      setUnsaved((s) => new Set(s).add(entry.card.id));
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  return (
    <div className="cookbook">
      <header className="cookbook__head">
        <h1>Cookbook</h1>
        <p className="cookbook__sub">The recipes you saved and the ones you made from videos. Cook one again, or put it on a week.</p>
      </header>

      {done ? (
        <div className="notice notice--ok" role="status">
          <Icon name="check" />
          <div className="notice__body">
            <strong>{done.title}</strong> is in your Box for {done.week.label}. <a href={href({ screen: "menu", week: done.week.id })}>See that Menu</a>
          </div>
        </div>
      ) : null}
      {error ? (
        <p className="notice notice--danger" role="alert">
          {error}
        </p>
      ) : null}

      <div className="cookbook__tools">
        <label className="field cookbook__search">
          <Icon name="search" size={18} />
          <input type="search" placeholder="Search your Cookbook" aria-label="Search your Cookbook" value={query} onChange={(e) => setQuery(e.target.value)} />
        </label>
        <div className="chips" role="group" aria-label="Show">
          {FILTERS.map((f) => (
            <button key={f.id} type="button" className="chip" aria-pressed={filter === f.id} onClick={() => setFilter(f.id)}>
              {f.label}
            </button>
          ))}
        </div>
      </div>

      {list.error ? <ErrorState message={list.error} onRetry={list.reload} /> : null}
      {list.loading && !list.data ? <Spinner /> : null}
      {list.data && !entries.length ? (
        <div className="cookbook__empty">
          <h2>Your Cookbook is empty</h2>
          <p>Press Save on a recipe you like, or make one from a video. It stays here for any week.</p>
          <a className="btn btn--primary" href={href({ screen: "menu" })}>
            Go to this week's Menu
          </a>
        </div>
      ) : null}
      {entries.length && !shown.length ? <p className="cookbook__none">Nothing in your Cookbook matches that.</p> : null}
      {shown.length ? (
        <div className="cookbook__grid">
          {shown.map((e) => (
            <CookbookCard
              key={e.card.id}
              entry={e}
              onPut={() => setPutting(e)}
              onUnsave={() => unsave(e)}
              onRated={(stars) => setRated((m) => new Map(m).set(e.card.id, stars))}
            />
          ))}
        </div>
      ) : null}

      {putting ? (
        <PutSheet
          entry={putting}
          weeks={weeks.data}
          weeksError={weeks.error}
          onClose={close}
          onDone={(week) => {
            setDone({ title: putting.card.title, week });
            setPutting(null);
          }}
        />
      ) : null}
    </div>
  );
}
