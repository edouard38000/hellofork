// TEST-ONLY fake RecipeAdapter over the shared fixtures. Scaling uses the same rounding as the core (src/lib/scale.ts).
import type { RecipeAdapter } from "../../contract";
import { CoreError } from "../../contract";
import { scaleRecipe } from "../../lib/scale";
import { cardOf, cookbookStatus, knownRecipe } from "../cookbook/fake";
import { type FakeStore, addJob, createFakeStore } from "../fixtures";
import { fakeRecipeText } from "./fakeText";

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
    // ticket #109
    shareText: async (id, people) => fakeRecipeText(scaleRecipe(recipe(id), people)),
    // A rough stand-in for the core's score (ticket #110, ranked and tested in the core), looser than it: other
    // written Recipes with a Menu card sharing the main protein or any one main ingredient (the Agent's Pantry flag
    // aside), most shared first; never itself nor a dish rated 1-2; at most 8. The core needs more in common (one
    // shared ingredient of sixteen isn't enough), so the fixture pair this shows may be empty in the core.
    similar: async (id) => {
      const me = recipe(id);
      const mains = (r: typeof me) => new Set(r.ingredients.filter((i) => !i.pantry).map((i) => i.name.toLowerCase()));
      const mine = mains(me);
      return [...store.recipes.values()]
        .filter((r) => r.id !== id && r.title !== me.title && (store.ratings.get(r.id) ?? 3) > 2)
        .map((r) => ({ r, shared: [...mains(r)].filter((n) => mine.has(n)).length + (r.mainProtein === me.mainProtein ? 2 : 0) }))
        .filter((x) => x.shared > 0)
        .sort((a, b) => b.shared - a.shared)
        .flatMap(({ r }) => {
          const card = cardOf(store, r.id);
          return card ? [{ ...card, recipeStatus: "ready" as const }] : [];
        })
        .slice(0, 8);
    },
  };
}
