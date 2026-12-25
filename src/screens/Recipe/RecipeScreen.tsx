// The Recipe page (ticket #9), laid out like a meal-kit service's recipe detail page: a full-width dish picture with a
// white card over its bottom (title, headline, tags, time / prep / calories / difficulty, Start cooking), then
// the ingredients with the 2 | 3 | 4 | 6 people switch (amounts scaled in the Rust core, `recipe.scale`) and
// "Not included in your delivery" for Pantry items (each row marked with the allergens it contains), nutrition per
// serving, utensils, allergens and the numbered cooking steps with their short titles. While the person's Agent is still writing the Recipe, the page says so and checks back.
// Lifted from the earlier recipe-video project's Recipe screen (hero, servings switch, ingredient rows, steps), restyled.
import { useState } from "react";
import type { People, RecipeCard, RecipeId, WeekId } from "../../contract";
import { PEOPLE } from "../../contract";
import { useAdapters } from "../../adapters";
import { minutesLabel } from "../../lib/format";
import { href } from "../../lib/router";
import { SaveButton } from "../../components/Cookbook/SaveButton";
import { StarRating } from "../../components/Cookbook/StarRating";
import { RecipeShare } from "../../components/Share/RecipeShare";
import { Icon } from "../../ui/Icon";
import { AppBar, ErrorState, Spinner } from "../../ui/components";
import { DishPicture, StepPicture } from "../../ui/pictures";
import { AllergenBadges, Glyph, IngredientLists, NutritionTable, RecipeMeta, RecipeWarnings, StepText, WritingNote, stepIngredients, useRecipe } from "./recipeShared";
import { SimilarRecipes } from "./SimilarRecipes";
import "./recipe.css";

/** a meal-kit service's segmented servings toggle: 2 | 3 | 4 | 6, the chosen one dark. */
export function PeopleSwitch({ value, onChange }: { value: People; onChange: (p: People) => void }) {
  return (
    <div className="rx-people" role="radiogroup" aria-label="Servings">
      {PEOPLE.map((p) => (
        <button key={p} type="button" role="radio" aria-checked={p === value} className="rx-people__opt" onClick={() => onChange(p)}>
          {p}
        </button>
      ))}
    </div>
  );
}

/** The Recipe isn't saved yet: being written (spinner), waiting in the queue, or failed, with Write it now. */
function Writing({ id, card }: { id: RecipeId; card: RecipeCard | null }) {
  return (
    <section className="rx-writing" aria-live="polite">
      {card?.recipeStatus === "failed" ? <Icon name="alert" size={40} /> : <Spinner label="Writing the recipe" />}
      <h1 className="rx-writing__title">{card?.title ?? "Your recipe"}</h1>
      <WritingNote id={id} card={card} />
    </section>
  );
}

export function RecipeScreen({ id, week }: { id: RecipeId; week?: WeekId }) {
  const { recipe: api } = useAdapters();
  const state = useRecipe(id, week);
  const [cookedNow, setCooked] = useState<boolean | null>(null);
  const { recipe, people } = state;
  const cooked = cookedNow ?? state.card?.cooked ?? false;

  if (state.error) return <ErrorState message={state.error} />;
  if (state.writing && !recipe) return <Writing id={id} card={state.card} />;
  if (!recipe) return <Spinner label="Loading the recipe" />;

  const cookRoute = { screen: "cook" as const, id, ...(week ? { week } : {}) };
  const markCooked = () => {
    if (!week) return;
    const next = !cooked;
    api.markCooked(id, week, next).then((card) => setCooked(card.cooked), () => undefined);
  };

  return (
    <article className="rx">
      <AppBar back={week ? { screen: "menu", week } : { screen: "menu" }} />
      <div className="rx-hero">
        <DishPicture picture={recipe.picture} alt={recipe.title} className="rx-hero__picture" />
      </div>
      <header className="rx-head card">
        <h1 className="rx-head__title">{recipe.title}</h1>
        <p className="rx-head__subtitle">{recipe.subtitle}</p>
        {recipe.tags.length ? (
          <ul className="rx-tags" aria-label="Tags">
            {recipe.tags.map((t) => (
              <li key={t} className="badge badge--green">
                {t}
              </li>
            ))}
          </ul>
        ) : null}
        <RecipeMeta recipe={recipe} />
        <RecipeWarnings warnings={recipe.warnings} />
        <div className="rx-actions">
          <a className="btn btn--primary rx-actions__cook" href={href(cookRoute)}>
            <Glyph name="play" size={20} /> Start cooking
          </a>
          {week ? (
            <button type="button" className="btn btn--secondary" aria-pressed={cooked} onClick={markCooked}>
              <Icon name="check" size={20} /> {cooked ? "Cooked" : "Mark as cooked"}
            </button>
          ) : null}
          <SaveButton recipeId={recipe.id} className="btn btn--secondary" />
        </div>
        <div className="rx-rating">
          <span className="muted">Your rating</span>
          <StarRating recipeId={recipe.id} title={recipe.title} />
        </div>
        <RecipeShare recipeId={recipe.id} title={recipe.title} people={people} />
        <p className="rx-head__desc">{recipe.description}</p>
      </header>

      <div className="rx-body">
        <section className="rx-section rx-ingredients" aria-labelledby="rx-ing-title">
          <div className="rx-section__head">
            <h2 id="rx-ing-title">Ingredients</h2>
            <div className="rx-people-wrap">
              <span className="muted">Servings</span>
              <PeopleSwitch value={people} onChange={state.setPeople} />
            </div>
          </div>
          <IngredientLists ingredients={recipe.ingredients} icons={recipe.ingredientIcons} />
        </section>

        <aside className="rx-side">
          <section className="rx-section" aria-labelledby="rx-nut-title">
            <h2 id="rx-nut-title">Nutrition Values</h2>
            <p className="muted rx-small">Per serving</p>
            <NutritionTable
              nutrition={recipe.nutrition}
              sources={recipe.nutritionSources}
              saltAssumed={recipe.saltAssumed}
            />
          </section>
          <section className="rx-section" aria-labelledby="rx-ut-title">
            <h2 id="rx-ut-title">Utensils</h2>
            <ul className="rx-utensils">
              {recipe.utensils.map((u) => (
                <li key={u}>{u}</li>
              ))}
            </ul>
          </section>
          <section className="rx-section" aria-labelledby="rx-al-title">
            <h2 id="rx-al-title">Allergens</h2>
            <AllergenBadges allergens={recipe.allergens} />
          </section>
        </aside>
      </div>

      <section className="rx-section rx-steps" aria-labelledby="rx-steps-title">
        <h2 id="rx-steps-title">Cooking Steps</h2>
        <ol className="rx-step-list">
          {recipe.steps.map((s) => (
            <li key={s.index} className="rx-step">
              <span className="rx-step__num" aria-hidden>
                {s.index}
              </span>
              <div className="rx-step__body">
                {s.title ? <h3 className="rx-step__title">{s.title}</h3> : null}
                <p>
                  <StepText text={s.text} ingredients={stepIngredients(recipe, s.ingredientIds)} />
                </p>
                {s.timerMinutes ? (
                  <span className="badge">
                    <Glyph name="timer" size={16} /> {minutesLabel(s.timerMinutes)}
                  </span>
                ) : null}
              </div>
              {/* ticket #148: the step's picture, small beside it; nothing for a step without one. */}
              <StepPicture picture={s.picture} dish={recipe.picture} className="rx-step__picture" />
            </li>
          ))}
        </ol>
        <a className="btn btn--primary btn--block rx-steps__cook" href={href(cookRoute)}>
          <Glyph name="play" size={20} /> Start cooking
        </a>
      </section>
      <SimilarRecipes id={recipe.id} />
    </article>
  );
}
