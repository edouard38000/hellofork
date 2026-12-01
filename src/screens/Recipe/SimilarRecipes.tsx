// Similar recipes (ticket #110): the Recipe page's row of up to 8 Recipes the person already has (every written
// Recipe: Menus, the Cookbook, video imports), ranked by the core (`recipe.similar`: shared main ingredients,
// protein, dish type, cuisine, tags, cook time). Hidden when nothing is similar, and while it loads or fails: it is a suggestion, never a blocker.
// Each card opens its Recipe page or goes on a week's Menu through the Cookbook's "Put it on a week" sheet.
import { useEffect, useState } from "react";
import type { RecipeCard, RecipeId, WeekSummary } from "../../contract";
import { useAdapters } from "../../adapters";
import { PutOnWeekSheet } from "../../components/Cookbook/PutOnWeekSheet";
import { minutesLabel } from "../../lib/format";
import { href } from "../../lib/router";
import { Icon } from "../../ui/Icon";
import { useAsync } from "../../ui/components";
import { DishPicture } from "../../ui/pictures";
import "./similar.css";

function SimilarCard({ card, onPut }: { card: RecipeCard; onPut: () => void }) {
  const meta = [minutesLabel(card.totalMinutes), card.calories ? `${card.calories} cal` : null].filter(Boolean).join(" · ");
  return (
    <li className="simcard" aria-label={card.title}>
      <a className="simcard__link" href={href({ screen: "recipe", id: card.id })}>
        <div className="simcard__media">
          <DishPicture picture={card.picture} alt={card.title} className="simcard__picture" />
        </div>
        <div className="simcard__body">
          <h3 className="simcard__title">{card.title}</h3>
          <p className="simcard__sub">{card.subtitle}</p>
          <span className="simcard__meta">{meta}</span>
        </div>
      </a>
      <div className="simcard__foot">
        <button type="button" className="btn btn--secondary simcard__put" onClick={onPut} aria-label={`Put ${card.title} on a week`}>
          <Icon name="plus" size={18} /> Put on a week
        </button>
      </div>
    </li>
  );
}

export function SimilarRecipes({ id }: { id: RecipeId }) {
  const { recipe, menu } = useAdapters();
  const similar = useAsync(() => recipe.similar(id), [recipe, id]);
  const [putting, setPutting] = useState<RecipeCard | null>(null);
  const [weeks, setWeeks] = useState<WeekSummary[] | null>(null);
  const [weeksError, setWeeksError] = useState<string | null>(null);
  const [done, setDone] = useState<{ title: string; week: WeekSummary } | null>(null);

  // The weeks load the first time the sheet opens.
  const wantWeeks = putting !== null && weeks === null;
  useEffect(() => {
    if (!wantWeeks) return;
    let live = true;
    setWeeksError(null);
    menu.listWeeks().then(
      (all) => live && setWeeks(all.filter((w) => w.kind !== "past")),
      (e: unknown) => live && setWeeksError(e instanceof Error ? e.message : String(e)),
    );
    return () => {
      live = false;
    };
  }, [menu, wantWeeks]);

  const cards = similar.data ?? [];
  if (!cards.length) return null;
  return (
    <section className="rx-similar" aria-labelledby="rx-similar-title">
      <h2 id="rx-similar-title">Similar recipes</h2>
      <p className="muted rx-small">Recipes you already have: your Menus, your Cookbook and your video imports.</p>
      {done ? (
        <div className="notice notice--ok" role="status">
          <Icon name="check" />
          <div className="notice__body">
            <strong>{done.title}</strong> is in your Box for {done.week.label}. <a href={href({ screen: "menu", week: done.week.id })}>See that Menu</a>
          </div>
        </div>
      ) : null}
      <ul className="rx-similar__row" aria-label="Similar recipes">
        {cards.map((c) => (
          <SimilarCard key={c.id} card={c} onPut={() => setPutting(c)} />
        ))}
      </ul>
      {putting ? (
        <PutOnWeekSheet
          card={putting}
          weeks={weeks}
          weeksError={weeksError}
          onClose={() => setPutting(null)}
          onDone={(w) => {
            setDone({ title: putting.title, week: w });
            setPutting(null);
          }}
        />
      ) : null}
    </section>
  );
}
