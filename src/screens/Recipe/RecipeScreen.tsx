// The Recipe page (ticket #9), laid out like a meal-kit service's recipe detail page: a full-width dish photo with a
// white card over its bottom (title, headline, tags, time / prep / calories / difficulty, Start cooking), then
// the ingredients with the 2 | 3 | 4 | 6 people switch (amounts scaled in the Rust core, `recipe.scale`) and
// "Not included in your delivery" for Pantry items (each row marked with the allergens it contains), nutrition per
// serving, utensils, allergens and the numbered cooking steps with their short titles. While the person's Agent is still writing the Recipe, the page says so and checks back.
// Lifted from the earlier recipe-video project's Recipe screen (hero, servings switch, ingredient rows, steps), restyled.
import { useState } from "react";
import type { Ingredient, People, RecipeCard, RecipeId, WeekId } from "../../contract";
import { PEOPLE } from "../../contract";
import { useAdapters } from "../../adapters";
import { formatAmount, minutesLabel, num } from "../../lib/format";
import { href } from "../../lib/router";
import { Icon } from "../../ui/Icon";
import { AppBar, ErrorState, Photo, Spinner } from "../../ui/components";
import { ContainsMark, DIFFICULTY_LABEL, Glyph, StepText, allergenLabel, stepIngredients, useRecipe } from "./recipeShared";
import "./recipe.css";

function IngredientRow({ ing }: { ing: Ingredient }) {
  return (
    <li className="rx-ing">
      <span className="rx-ing__amount num">{formatAmount(ing.amount, ing.unit)}</span>
      <span className="rx-ing__name">
        {ing.name}
        {ing.note ? <span className="rx-ing__note"> · {ing.note}</span> : null}
        <ContainsMark allergens={ing.contains} />
      </span>
    </li>
  );
}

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

const NUTRITION: { key: keyof import("../../contract").Nutrition; label: string; unit: string }[] = [
  { key: "energyKcal", label: "Calories", unit: "kcal" },
  { key: "fatG", label: "Fat", unit: "g" },
  { key: "saturatedFatG", label: "Saturated Fat", unit: "g" },
  { key: "carbohydrateG", label: "Carbohydrate", unit: "g" },
  { key: "sugarG", label: "Sugar", unit: "g" },
  { key: "dietaryFiberG", label: "Dietary Fiber", unit: "g" },
  { key: "proteinG", label: "Protein", unit: "g" },
  { key: "cholesterolMg", label: "Cholesterol", unit: "mg" },
  { key: "sodiumMg", label: "Sodium", unit: "mg" },
];

/** The Recipe isn't saved yet: being written (spinner), waiting in the queue, or failed. "Write it now" starts
 *  it (`recipe.write`) unless the Agent is already on it. */
function Writing({ id, card }: { id: RecipeId; card: RecipeCard | null }) {
  const { recipe } = useAdapters();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const status = card?.recipeStatus ?? null;
  const writing = status === "writing" || busy;
  const write = () => {
    setBusy(true);
    setError(null);
    recipe
      .write(id)
      .catch((e: unknown) => setError(e instanceof Error ? e.message : String(e)))
      .finally(() => setBusy(false));
  };
  return (
    <section className="rx-writing" aria-live="polite">
      {status === "failed" ? <Icon name="alert" size={40} /> : <Spinner label="Writing the recipe" />}
      <h1 className="rx-writing__title">{card?.title ?? "Your recipe"}</h1>
      <p className="muted">
        {status === "failed"
          ? "Your AI couldn't write this recipe. Try again."
          : status === "writing"
            ? "Your AI is writing this recipe. It shows up here as soon as it's ready."
            : "Your AI writes this recipe soon. It shows up here as soon as it's ready."}
      </p>
      {error ? <p className="notice notice--danger">{error}</p> : null}
      <button type="button" className="btn btn--secondary" disabled={writing} onClick={write}>
        {writing ? "Writing it now" : status === "failed" ? "Try again" : "Write it now"}
      </button>
    </section>
  );
}

export function RecipeScreen({ id, week }: { id: RecipeId; week?: WeekId }) {
  const { photos, recipe: api } = useAdapters();
  const state = useRecipe(id, week);
  const [cookedNow, setCooked] = useState<boolean | null>(null);
  const { recipe, people } = state;
  const cooked = cookedNow ?? state.card?.cooked ?? false;

  if (state.error) return <ErrorState message={state.error} />;
  if (state.writing && !recipe) return <Writing id={id} card={state.card} />;
  if (!recipe) return <Spinner label="Loading the recipe" />;

  const inBox = recipe.ingredients.filter((i) => !i.pantry);
  const pantry = recipe.ingredients.filter((i) => i.pantry);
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
        <Photo photo={recipe.photo} src={recipe.photo ? photos.src(recipe.photo) : null} alt={recipe.title} className="rx-hero__photo" credit />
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
        <dl className="rx-meta">
          <div>
            <dt>
              <Icon name="clock" size={22} /> Total time
            </dt>
            <dd>{minutesLabel(recipe.totalMinutes)}</dd>
          </div>
          <div>
            <dt>
              <Glyph name="knife" /> Prep time
            </dt>
            <dd>{minutesLabel(recipe.prepMinutes)}</dd>
          </div>
          <div>
            <dt>
              <Glyph name="flame" /> Calories
            </dt>
            <dd>{Math.round(recipe.nutrition.energyKcal)} kcal</dd>
          </div>
          <div>
            <dt>
              <Glyph name="gauge" /> Difficulty
            </dt>
            <dd>{DIFFICULTY_LABEL[recipe.difficulty]}</dd>
          </div>
        </dl>
        <div className="rx-actions">
          <a className="btn btn--primary rx-actions__cook" href={href(cookRoute)}>
            <Glyph name="play" size={20} /> Start cooking
          </a>
          {week ? (
            <button type="button" className="btn btn--secondary" aria-pressed={cooked} onClick={markCooked}>
              <Icon name="check" size={20} /> {cooked ? "Cooked" : "Mark as cooked"}
            </button>
          ) : null}
        </div>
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
          <ul className="rx-ing-list" aria-label="In your box">
            {inBox.map((i) => (
              <IngredientRow key={i.id} ing={i} />
            ))}
          </ul>
          {pantry.length ? (
            <>
              <h3 className="rx-sub">Not included in your delivery</h3>
              <ul className="rx-ing-list rx-ing-list--pantry" aria-label="Not included in your delivery">
                {pantry.map((i) => (
                  <IngredientRow key={i.id} ing={i} />
                ))}
              </ul>
            </>
          ) : null}
        </section>

        <aside className="rx-side">
          <section className="rx-section" aria-labelledby="rx-nut-title">
            <h2 id="rx-nut-title">Nutrition Values</h2>
            <p className="muted rx-small">Per serving</p>
            <table className="rx-nutrition">
              <tbody>
                {NUTRITION.map((n) => (
                  <tr key={n.key}>
                    <th scope="row">{n.label}</th>
                    <td className="num">
                      {num(Math.round(recipe.nutrition[n.key]))} {n.unit}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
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
            {recipe.allergens.length ? (
              <ul className="rx-allergens">
                {recipe.allergens.map((a) => (
                  <li key={a} className="badge">
                    {allergenLabel(a)}
                  </li>
                ))}
              </ul>
            ) : (
              <p className="muted">None of the 9 major allergens.</p>
            )}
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
            </li>
          ))}
        </ol>
        <a className="btn btn--primary btn--block rx-steps__cook" href={href(cookRoute)}>
          <Glyph name="play" size={20} /> Start cooking
        </a>
      </section>
    </article>
  );
}
