// The Menu's quick view (ticket #61): a click on a card opens the Recipe over the Menu instead of leaving it. The
// dish's picture with the title and subtitle under it (ticket #104: on the panel, never over the picture), the meta row, description, allergens, ingredients for the Plan's people with the Pantry
// split, nutrition, and the steps folded behind "See the steps"; Add / Remove, Swap and "Open the full recipe".
// The open card sits in the Menu's URL (#/menu?week=…&view=<recipe id>), so Back closes it and a link reopens it.
// A Recipe the Agent hasn't written yet shows the card's data and the "being written" note with Write it now.
// At phone width and in the Phone companion it is a full-screen sheet. The pieces it shows come from the Recipe
// page (recipeShared.tsx), so the two never disagree.
import { useEffect, useState } from "react";
import type { RecipeCard, RecipeId, WeekId } from "../../contract";
import { isPhone } from "../../adapters";
import { minutesLabel } from "../../lib/format";
import { href } from "../../lib/router";
import { SaveButton } from "../../components/Cookbook/SaveButton";
import { Icon } from "../../ui/Icon";
import { Modal } from "../../ui/Modal";
import { Spinner } from "../../ui/components";
import { DishPicture } from "../../ui/pictures";
import { AllergenBadges, IngredientLists, NutritionTable, RecipeMeta, RecipeWarnings, StepText, WritingNote, stepIngredients, useRecipe } from "../Recipe/recipeShared";
import "../Recipe/recipe.css";
import "./quick-view.css";

/** Below this width the quick view is a full-screen sheet (the app's tablet breakpoint). */
export const SHEET_BELOW_PX = 768;

/** The open card's id from a Menu hash ("#/menu?week=2026-W49&view=r_1" → "r_1"); null when none is open. */
export function parseView(hash: string): RecipeId | null {
  const [path, query = ""] = hash.replace(/^#/, "").split("?");
  if (path.split("/").filter(Boolean)[0] !== "menu") return null;
  return new URLSearchParams(query).get("view") || null;
}

/** The Menu of `week` with `id`'s quick view open. */
export function viewHref(week: WeekId, id: RecipeId): string {
  return `${href({ screen: "menu", week })}&view=${encodeURIComponent(id)}`;
}

/** The open card's id, following hash changes (Back closes the quick view). */
export function useView(): RecipeId | null {
  const [view, setView] = useState(() => parseView(location.hash));
  useEffect(() => {
    const on = () => setView(parseView(location.hash));
    window.addEventListener("hashchange", on);
    return () => window.removeEventListener("hashchange", on);
  }, []);
  return view;
}

/** True at phone width, following resizes. */
function useNarrow(): boolean {
  const [narrow, setNarrow] = useState(() => window.innerWidth < SHEET_BELOW_PX);
  useEffect(() => {
    const on = () => setNarrow(window.innerWidth < SHEET_BELOW_PX);
    window.addEventListener("resize", on);
    return () => window.removeEventListener("resize", on);
  }, []);
  return narrow;
}

export function QuickView({
  card,
  week,
  picked,
  canPick,
  busy,
  onPick,
  onSwap,
  onClose,
}: {
  card: RecipeCard;
  week: WeekId;
  picked: boolean;
  canPick: boolean;
  /** Picks and swaps are off (the Menu is being written, a past week, or this card is being swapped). */
  busy: boolean;
  onPick: () => void;
  onSwap: () => void;
  onClose: () => void;
}) {
  const state = useRecipe(card.id, week);
  const narrow = useNarrow();
  const [steps, setSteps] = useState(false);
  const { recipe, people } = state;
  // The card's status is read again while the Recipe is missing; fall back to the Menu's copy until it answers.
  const live = state.card ?? card;

  return (
    <Modal label={card.title} onClose={onClose} sheet={narrow || isPhone()} className="qv">
      <div className="qv__hero">
        <DishPicture picture={recipe?.picture ?? card.picture} alt={card.title} className="qv__picture" />
      </div>
      <div className="qv__titles">
        <h2 className="qv__title">{card.title}</h2>
        {card.subtitle ? <p className="qv__subtitle">{card.subtitle}</p> : null}
      </div>

      <div className="qv__body">
        <div className="qv__actions">
          <button
            type="button"
            className={`btn ${picked ? "btn--primary" : "btn--secondary"}`}
            aria-pressed={picked}
            disabled={busy || (!picked && !canPick)}
            onClick={onPick}
          >
            {picked ? <Icon name="check" size={18} /> : <Icon name="plus" size={18} />}
            {picked ? "Added" : "Add"}
          </button>
          <button type="button" className="btn btn--ghost" disabled={busy} onClick={onSwap}>
            <Icon name="refresh" size={18} /> Swap
          </button>
          <SaveButton recipeId={card.id} />
          <a className="btn btn--ghost qv__full" href={href({ screen: "recipe", id: card.id, week })}>
            Open the full recipe <Icon name="chevron" size={18} />
          </a>
        </div>

        {state.error ? (
          <p className="notice notice--danger">{state.error}</p>
        ) : recipe ? (
          <>
            <RecipeMeta recipe={recipe} />
            <RecipeWarnings warnings={recipe.warnings} />
            {recipe.description ? <p className="qv__desc">{recipe.description}</p> : null}

            <section className="qv__section" aria-labelledby="qv-al-title">
              <h3 id="qv-al-title">Allergens</h3>
              <AllergenBadges allergens={recipe.allergens} />
            </section>

            <div className="qv__cols">
              <section className="qv__section" aria-labelledby="qv-ing-title">
                <h3 id="qv-ing-title">Ingredients</h3>
                <p className="muted qv__small">
                  For {people} people
                </p>
                <IngredientLists ingredients={recipe.ingredients} icons={recipe.ingredientIcons} Sub="h4" />
              </section>
              <section className="qv__section" aria-labelledby="qv-nut-title">
                <h3 id="qv-nut-title">Nutrition Values</h3>
                <p className="muted qv__small">Per serving</p>
                <NutritionTable nutrition={recipe.nutrition} />
              </section>
            </div>

            <section className="qv__section qv__steps">
              <button type="button" className="btn btn--secondary btn--block" aria-expanded={steps} aria-controls="qv-steps" onClick={() => setSteps((s) => !s)}>
                {steps ? "Hide the steps" : "See the steps"}
              </button>
              {steps ? (
                <ol id="qv-steps" className="qv__step-list" aria-label="Steps">
                  {recipe.steps.map((s) => (
                    <li key={s.index} className="qv__step">
                      <span className="qv__step-num" aria-hidden>
                        {s.index}
                      </span>
                      <div>
                        {s.title ? <h4 className="qv__step-title">{s.title}</h4> : null}
                        <p>
                          <StepText text={s.text} ingredients={stepIngredients(recipe, s.ingredientIds)} />
                        </p>
                      </div>
                    </li>
                  ))}
                </ol>
              ) : null}
            </section>
          </>
        ) : state.writing ? (
          <section className="qv__writing" aria-live="polite">
            <p className="qv__card-meta">
              <Icon name="clock" size={18} /> {minutesLabel(card.totalMinutes)} · {card.calories} cal
              {card.tags.length ? ` · ${card.tags.join(" • ")}` : null}
            </p>
            <div className="qv__writing-note">
              {live.recipeStatus === "failed" ? <Icon name="alert" size={28} /> : <Spinner label="Writing the recipe" />}
              <div>
                <WritingNote id={card.id} card={live} />
              </div>
            </div>
          </section>
        ) : (
          <Spinner label="Loading the recipe" />
        )}
      </div>
    </Modal>
  );
}
