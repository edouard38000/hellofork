import type { CookbookAdapter, RecipeId, Transport, WeekId } from "../../contract";

/** The real CookbookAdapter: each method is one core API call (ticket #108). */
export function createCookbookAdapter(t: Transport): CookbookAdapter {
  return {
    list: () => t.call("cookbook.list"),
    get: (recipeId: RecipeId) => t.call("cookbook.get", { recipeId }),
    save: (recipeId: RecipeId) => t.call("cookbook.save", { recipeId }),
    unsave: (recipeId: RecipeId) => t.call("cookbook.unsave", { recipeId }),
    putOnWeek: (recipeId: RecipeId, week: WeekId, swapOut: RecipeId | null) => t.call("cookbook.putOnWeek", { recipeId, week, swapOut }),
  };
}
