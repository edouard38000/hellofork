// The Box's recipes, each with Copy, Share… and Print recipe card at the Box's servings (ticket #109): the Box is
// where the person sees the week's Recipes together, so they can print the week's cards or send one on from here.
import type { People, RecipeId } from "../../contract";
import { PEOPLE } from "../../contract";
import { RecipeShare } from "../../components/Share/RecipeShare";
import { href } from "../../lib/router";

export function BoxRecipes({ recipeIds, titles, people, week }: { recipeIds: RecipeId[]; titles: Map<RecipeId, string>; people: number; week: string }) {
  if (!recipeIds.length) return null;
  const servings = (PEOPLE as readonly number[]).includes(people) ? (people as People) : undefined;
  return (
    <section className="box__section" aria-labelledby="box-recipes">
      <h2 id="box-recipes" className="box__heading">
        Your recipes <span className="box__count num">{recipeIds.length}</span>
      </h2>
      <ul className="box__list box__recipes card">
        {recipeIds.map((id) => {
          const title = titles.get(id) ?? "Recipe";
          return (
            <li key={id} className="box-recipe">
              <a className="box-recipe__title" href={href({ screen: "recipe", id, week })}>
                {title}
              </a>
              <RecipeShare recipeId={id} title={title} people={servings} compact />
            </li>
          );
        })}
      </ul>
    </section>
  );
}
