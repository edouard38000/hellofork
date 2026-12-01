// Past weeks (ticket #11), after a meal-kit service's past deliveries: one section per earlier week, newest first, with
// what was picked, which Recipes were cooked and the Order. A card opens the Recipe through the usual recipe route;
// "Cook again" puts it on this week's or a coming week's Menu (menu.addToWeek, no Agent run).
// Ordered weeks (ticket #112) show here too, even before they end, and the person can undo the mark
// (menu.markOrdered): a week marked by mistake isn't stuck.
// Lifted from the earlier recipe-video project's Home screen (web/src/screens/Home.tsx): the section heads, the card with its picture link
// and corner button, the list skeleton, the empty state and the sheet behind the corner button.
import { useCallback, useState } from "react";
import type { Menu, PastWeek, RecipeCard, WeekSummary } from "../../contract";
import { useAdapters } from "../../adapters";
import { minutesLabel } from "../../lib/format";
import { href } from "../../lib/router";
import { StarRating } from "../../components/Cookbook/StarRating";
import { Icon } from "../../ui/Icon";
import { Sheet } from "../../ui/Sheet";
import { ErrorState, Spinner, useAsync } from "../../ui/components";
import { DishPicture } from "../../ui/pictures";
import "./past-weeks.css";

const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;

/** "3 recipes · 2 cooked · Ordered at Safeway". Ordered only when the person said so; an Order run alone is a
 *  filled cart. */
export function weekLine(p: PastWeek): string {
  const parts = [plural(p.picks.length, "recipe"), `${p.picks.filter((c) => c.cooked).length} cooked`];
  if (p.week.ordered) parts.push(p.order ? `Ordered at ${p.order.store.name}` : "Ordered");
  else if (p.order) parts.push(p.order.complete ? `Cart filled at ${p.order.store.name}` : `Order at ${p.order.store.name} stopped partway`);
  return parts.join(" · ");
}

/** The Menu tab names: "This week", "Next week", "In 2 weeks". */
function whenLabel(w: WeekSummary, i: number): string {
  if (w.kind === "current") return "This week";
  return i <= 1 ? "Next week" : `In ${i} weeks`;
}

function PastCard({ card, week, canAgain, onAgain }: { card: RecipeCard; week: string; canAgain: boolean; onAgain: () => void }) {
  const meta = [minutesLabel(card.totalMinutes), `${card.calories} cal`].join(" · ");
  return (
    <article className={`pcard${card.cooked ? " pcard--cooked" : ""}`} aria-label={card.title}>
      <a className="pcard__link" href={href({ screen: "recipe", id: card.id, week })}>
        <div className="pcard__media">
          <DishPicture picture={card.picture} alt={card.title} className="pcard__picture" />
          {card.cooked ? (
            <span className="pcard__cooked">
              <Icon name="check" size={16} /> Cooked
            </span>
          ) : null}
        </div>
        <div className="pcard__body">
          <h3 className="pcard__title">{card.title}</h3>
          <p className="pcard__sub">{card.subtitle}</p>
          <span className="pcard__meta">{meta}</span>
        </div>
      </a>
      <div className="pcard__foot">
        <StarRating recipeId={card.id} title={card.title} size={20} />
        <button type="button" className="btn btn--secondary pcard__again" onClick={onAgain} disabled={!canAgain || card.recipeStatus !== "ready"} aria-label={`Cook ${card.title} again`}>
          <Icon name="plus" size={18} /> Cook again
        </button>
      </div>
    </article>
  );
}

/** An Ordered week's undo: takes the mark back (menu.markOrdered). */
function UndoOrdered({ week, onUndone }: { week: WeekSummary; onUndone: (w: WeekSummary) => void }) {
  const { menu } = useAdapters();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const undo = () => {
    setBusy(true);
    setError(null);
    menu.markOrdered(week.id, false).then(onUndone, (e: unknown) => {
      setError(e instanceof Error ? e.message : String(e));
      setBusy(false);
    });
  };
  return (
    <>
      <button type="button" className="btn btn--ghost pweek__undo" disabled={busy} onClick={undo} aria-label={`Undo Ordered for ${week.label}`}>
        Undo Ordered
      </button>
      {error ? (
        <p className="again__error" role="alert">
          {error}
        </p>
      ) : null}
    </>
  );
}

function WeekSection({
  past,
  canAgain,
  onAgain,
  onUnordered,
}: {
  past: PastWeek;
  canAgain: boolean;
  onAgain: (card: RecipeCard) => void;
  onUnordered: (w: WeekSummary) => void;
}) {
  const titleId = `past-${past.week.id}`;
  return (
    <section className="pweek" aria-labelledby={titleId}>
      <div className="pweek__head">
        <h2 id={titleId}>{past.week.label}</h2>
        <span className="pweek__line">{weekLine(past)}</span>
        {past.week.ordered ? <UndoOrdered week={past.week} onUndone={onUnordered} /> : null}
      </div>
      {past.picks.length ? (
        <div className="pweek__grid">
          {past.picks.map((c) => (
            <PastCard key={c.id} card={c} week={past.week.id} canAgain={canAgain} onAgain={() => onAgain(c)} />
          ))}
        </div>
      ) : (
        <p className="pweek__none">No recipes picked that week.</p>
      )}
    </section>
  );
}

/** The sheet behind "Cook again": this week and the next two, as the Menu tabs show them. */
function AgainSheet({
  card,
  weeks,
  onClose,
  onAdded,
}: {
  card: RecipeCard;
  weeks: WeekSummary[];
  onClose: () => void;
  onAdded: (menu: Menu, week: WeekSummary, already: boolean) => void;
}) {
  const { menu } = useAdapters();
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  async function add(week: WeekSummary) {
    setBusy(week.id);
    setError(null);
    try {
      // menu.addToWeek leaves a Menu that already has the card as it is: say so instead of "is on the Menu".
      const current = await menu.getMenu(week.id);
      if (current.cards.some((c) => c.id === card.id)) onAdded(current, week, true);
      else onAdded(await menu.addToWeek(card.id, week.id), week, false);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setBusy(null);
    }
  }
  return (
    <Sheet label={`Cook ${card.title} again`} onClose={onClose}>
      <div className="again">
        <h2 className="again__title">Cook it again</h2>
        <p className="again__sub">Put {card.title} on a week's Menu. Your Agent doesn't need to write it again.</p>
        <div className="again__weeks" role="group" aria-label="Weeks">
          {weeks.map((w, i) => (
            <button key={w.id} type="button" className="btn btn--secondary again__week" disabled={busy !== null} onClick={() => void add(w)} aria-label={`Add to ${whenLabel(w, i)}, ${w.label}`}>
              <span className="again__when">{whenLabel(w, i)}</span>
              <span className="again__dates">{w.label}</span>
              {busy === w.id ? <Spinner /> : <Icon name="chevron" size={18} />}
            </button>
          ))}
        </div>
        {error ? (
          <p className="again__error" role="alert">
            {error}
          </p>
        ) : null}
      </div>
    </Sheet>
  );
}

function ListSkeleton() {
  return (
    <div className="pweek__grid" aria-busy>
      {[0, 1, 2].map((i) => (
        <div key={i} className="pcard pcard--ghost" />
      ))}
    </div>
  );
}

export function PastWeeksScreen() {
  const { menu } = useAdapters();
  const past = useAsync(() => menu.listPastWeeks(), [menu]);
  const weeks = useAsync(() => menu.listWeeks(), [menu]);
  const [again, setAgain] = useState<RecipeCard | null>(null);
  const [added, setAdded] = useState<{ title: string; week: WeekSummary; already: boolean } | null>(null);
  const [unordered, setUnordered] = useState<WeekSummary | null>(null);
  const { setData: setPast } = past;
  const close = useCallback(() => setAgain(null), []);

  return (
    <div className="past">
      <header className="past__head">
        <h1>Past weeks</h1>
        <p className="past__sub">What you picked, cooked and ordered. Bring a favorite back to a coming week.</p>
      </header>

      {added ? (
        <div className="notice notice--ok" role="status">
          <Icon name="check" />
          <div className="notice__body">
            <strong>{added.title}</strong> {added.already ? "is already on the Menu for" : "is on the Menu for"} {added.week.label}.{" "}
            <a href={href({ screen: "menu", week: added.week.id })}>See that Menu</a>
          </div>
        </div>
      ) : null}

      {unordered ? (
        <div className="notice notice--info" role="status">
          <Icon name="info" />
          <div className="notice__body">{unordered.label} is no longer marked as ordered.</div>
        </div>
      ) : null}

      {past.error ? <ErrorState message={past.error} onRetry={past.reload} /> : null}
      {weeks.error ? <ErrorState message={weeks.error} onRetry={weeks.reload} /> : null}
      {past.loading && !past.data ? <ListSkeleton /> : null}
      {past.data && !past.data.length ? (
        <div className="past__empty">
          <h2>No past weeks yet</h2>
          <p>Weeks you picked recipes for show up here once they're over.</p>
          <a className="btn btn--primary" href={href({ screen: "menu" })}>
            Go to this week's Menu
          </a>
        </div>
      ) : null}
      {past.data?.map((p) => (
        <WeekSection
          key={p.week.id}
          past={p}
          canAgain={weeks.data !== null}
          onAgain={setAgain}
          onUnordered={(w) => {
            setUnordered(w);
            // The week loses its mark; this week or a coming one leaves Past weeks once it isn't Ordered.
            setPast((past.data ?? []).flatMap((x) => (x.week.id !== w.id ? [x] : w.kind === "past" ? [{ ...x, week: w }] : [])));
          }}
        />
      ))}

      {again && weeks.data ? (
        <AgainSheet
          card={again}
          weeks={weeks.data}
          onClose={close}
          onAdded={(_, week, already) => {
            setAdded({ title: again.title, week, already });
            setAgain(null);
          }}
        />
      ) : null}
    </div>
  );
}
