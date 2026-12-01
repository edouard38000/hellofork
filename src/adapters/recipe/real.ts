import type { People, RecipeAdapter, RecipeId, Stars, Transport, WeekId } from "../../contract";

/** The real RecipeAdapter: each method is one core API call (ticket #3, #9 fills the core side). */
export function createRecipeAdapter(t: Transport): RecipeAdapter {
  return {
    get: (id: RecipeId) => t.call("recipe.get", { id }),
    write: (id: RecipeId) => t.call("recipe.write", { id }),
    scale: (id: RecipeId, people: People) => t.call("recipe.scale", { id, people }),
    markCooked: (id: RecipeId, week: WeekId, cooked: boolean) => t.call("recipe.markCooked", { id, week, cooked }),
    keepAwake: (on: boolean) => t.call("recipe.keepAwake", { on }),
    rate: (id: RecipeId, stars: Stars) => t.call("recipe.rate", { id, stars }),
    // ticket #109
    shareText: (id: RecipeId, people: People) => t.call("recipe.shareText", { id, people }),
    similar: (id: RecipeId) => t.call("recipe.similar", { id }),
  };
}
