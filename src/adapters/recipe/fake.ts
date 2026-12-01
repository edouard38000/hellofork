// TEST-ONLY fake RecipeAdapter over the shared fixtures. Scaling uses the same rounding as the core (src/lib/scale.ts).
import type { RecipeAdapter } from "../../contract";
import { CoreError } from "../../contract";
import { scaleRecipe } from "../../lib/scale";
import { cookbookStatus, knownRecipe } from "../cookbook/fake";
import { type FakeStore, addJob, createFakeStore } from "../fixtures";

export function createFakeRecipeAdapter(store: FakeStore = createFakeStore()): RecipeAdapter {
  const recipe = (id: string) => {
    const r = store.recipes.get(id);
    if (!r) throw new CoreError("not_found", `No recipe ${id}.`);
    return r;
  };
  return {
    get: async (id) => store.recipes.get(id) ?? null,
    write: async (id) => addJob(store, { kind: "recipe", status: "writing", stepLabel: "Writing the recipe", recipeId: id }),
    scale: async (id, people) => scaleRecipe(recipe(id), people),
    markCooked: async (id, week, cooked) => {
      const menu = store.menus.get(week);
      const card = menu?.cards.find((c) => c.id === id);
      if (!menu || !card) throw new CoreError("not_found", `${id} is not on the ${week} Menu.`);
      const next = { ...card, cooked };
      store.menus.set(week, { ...menu, cards: menu.cards.map((c) => (c.id === id ? next : c)) });
      return next;
    },
    keepAwake: async (on) => {
      store.awake = on;
    },
    rate: async (id, stars) => {
      knownRecipe(store, id);
      if (!Number.isInteger(stars) || stars < 1 || stars > 5) throw new CoreError("invalid", "a Rating is 1 to 5 stars");
      store.ratings.set(id, stars);
      return cookbookStatus(store, id);
    },
  };
}
