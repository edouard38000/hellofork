// The printable recipe card (ticket #109, parity a parity row): a two-page card for `window.print()`. Page 1: the dish
// picture (the core's SVG drawing, never a photo), the title, ingredients at the chosen servings with their icons,
// allergens and nutrition per serving. Page 2: the numbered steps with their titles and Step pictures (ticket #150).
// `share.css` hides the app and shows only this card when it prints, in black on white.
import type { Ingredient, ScaledRecipe } from "../../contract";
import { formatAmount, minutesLabel } from "../../lib/format";
import { DishPicture, StepPicture, iconUrl, GENERIC_ICON } from "../../ui/pictures";
import { DIFFICULTY_LABEL, NutritionTable, allergenLabel } from "../../screens/Recipe/recipeShared";

function Row({ ing, icon }: { ing: Ingredient; icon: string | undefined }) {
  return (
    <li className="pc-ing">
      {/* Eager, unlike FoodIcon: the card prints as soon as its pictures are in. */}
      <img className="pc-ing__icon" src={iconUrl(icon || GENERIC_ICON)} width={20} height={20} alt="" aria-hidden="true" />
      <span className="pc-ing__amount">{formatAmount(ing.amount, ing.unit)}</span>
      <span className="pc-ing__name">
        {ing.name}
        {ing.note ? <span className="pc-ing__note">, {ing.note}</span> : null}
      </span>
    </li>
  );
}

export function PrintCard({ recipe }: { recipe: ScaledRecipe }) {
  const inBox = recipe.ingredients.filter((i) => !i.pantry);
  const pantry = recipe.ingredients.filter((i) => i.pantry);
  const facts = [`Serves ${recipe.people}`, `${minutesLabel(recipe.totalMinutes)} total`, DIFFICULTY_LABEL[recipe.difficulty]];
  return (
    <article className="pc" aria-label={`Recipe card: ${recipe.title}`}>
      <section className="pc-page pc-page--front">
        <header className="pc-head">
          <h1 className="pc-title">{recipe.title}</h1>
          {recipe.subtitle ? <p className="pc-subtitle">{recipe.subtitle}</p> : null}
          <p className="pc-facts">{facts.join(" · ")}</p>
        </header>
        <DishPicture picture={recipe.picture} alt={recipe.title} className="pc-picture" />
        <div className="pc-cols">
          <section className="pc-ingredients">
            <h2>Ingredients</h2>
            <ul className="pc-ing-list" aria-label="Ingredients">
              {inBox.map((i) => (
                <Row key={i.id} ing={i} icon={recipe.ingredientIcons[i.id]} />
              ))}
            </ul>
            {pantry.length ? (
              <>
                <h3>Pantry items</h3>
                <ul className="pc-ing-list" aria-label="Pantry items">
                  {pantry.map((i) => (
                    <Row key={i.id} ing={i} icon={recipe.ingredientIcons[i.id]} />
                  ))}
                </ul>
              </>
            ) : null}
          </section>
          <aside className="pc-side">
            <h2>Allergens</h2>
            <p className="pc-allergens">{recipe.allergens.length ? recipe.allergens.map(allergenLabel).join(", ") : "None of the 9 major allergens."}</p>
            <h2>Nutrition per serving</h2>
            <NutritionTable nutrition={recipe.nutrition} />
          </aside>
        </div>
      </section>
      <section className="pc-page pc-page--steps">
        <header className="pc-head pc-head--steps">
          <h2 className="pc-steps-title">Cooking steps</h2>
          <p className="pc-facts">
            {recipe.title} · Serves {recipe.people}
          </p>
        </header>
        <ol className="pc-steps">
          {recipe.steps.map((s) => (
            <li key={s.index} className="pc-step">
              <span className="pc-step__num" aria-hidden>
                {s.index}
              </span>
              <div>
                {s.title ? <h3 className="pc-step__title">{s.title}</h3> : null}
                <p>{s.text.replaceAll("**", "")}</p>
              </div>
              {/* ticket #150: the step's picture at the right, as on the Recipe page; nothing for a step without one. */}
              <StepPicture picture={s.picture} dish={recipe.picture} className="pc-step__picture" />
            </li>
          ))}
        </ol>
      </section>
    </article>
  );
}
