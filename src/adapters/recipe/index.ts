// RecipeAdapter: screens import `recipe` from here, never real.ts or fake.ts.
import { transport } from "../transport";
import { createRecipeAdapter } from "./real";

export type { Job, People, Recipe, RecipeAdapter, RecipeCard, RecipeId, ScaledRecipe, WeekId } from "../../contract";
export { createRecipeAdapter };

export const recipe = createRecipeAdapter(transport);
