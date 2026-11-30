import type { Ingredient, Recipe, ScaledRecipe, Unit } from "../contract";

// Lifted from the earlier recipe-video project, moved to US units. The core's `recipe.scale` is the source of truth (ticket #9 owns it);
// this mirror serves the test fakes and instant display while the core answers. Keep the rounding the same.

/** Scales one amount; pinches and "to taste" stay as they are. */
export function scaleAmount(amount: number | null, unit: Unit, factor: number): number | null {
  if (amount === null || unit === "pinch" || unit === "to_taste") return amount;
  const v = amount * factor;
  switch (unit) {
    case "count":
    case "clove":
    case "can":
      return Math.max(0.5, Math.round(v * 2) / 2);
    case "tsp":
    case "tbsp":
    case "cup":
      return Math.max(0.25, Math.round(v * 4) / 4);
    case "oz":
    case "fl_oz":
    case "lb":
      return Math.round(v * 4) / 4;
    default:
      return v >= 100 ? Math.round(v / 5) * 5 : Math.round(v);
  }
}

export function scaleIngredient(i: Ingredient, factor: number): Ingredient {
  return { ...i, amount: scaleAmount(i.amount, i.unit, factor) };
}

/** A Recipe scaled for `people`, always from its base amounts (rescaling rounded amounts would drift). */
export function scaleRecipe(r: Recipe, people: number): ScaledRecipe {
  const base = r.baseServings > 0 ? r.baseServings : people;
  const factor = people / base;
  return { ...r, people, factor, ingredients: r.ingredients.map((i) => scaleIngredient(i, factor)) };
}
