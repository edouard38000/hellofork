import type { Ingredient, Recipe, ScaledRecipe, Unit } from "../contract";

// Mirror of the core's scaler (crates/hellofork-core/src/recipes/scale.rs, ticket #9), which `recipe.scale`
// answers with and is the source of truth; this copy serves the test fakes. Keep the rules the same:
// spoons and cups round to kitchen fractions (¼ ⅓ ½ ⅔ ¾, at least ¼) and move up a unit only when they land
// exactly on one (tsp → tbsp only on the quarter; 6 tsp → 2 tbsp, 16 tsp → ⅓ cup, 8 tbsp → ½ cup, 24 oz → 1½ lb, 16 fl oz → 2 cups); counts and cans to the
// half, cloves to the whole; oz to the half under 4, else whole; lb to the quarter; g and ml to the whole, to 5
// from 100. Pinches and "to taste" stay.

const FRACTIONS = [0, 0.25, 1 / 3, 0.5, 2 / 3, 0.75, 1];
const round2 = (v: number) => Math.round(v * 100) / 100;
const roundTo = (v: number, steps: number) => Math.round(v * steps) / steps;

function kitchen(v: number): number {
  const whole = Math.floor(v);
  const frac = v - whole;
  let best = 0;
  for (const f of FRACTIONS) if (Math.abs(f - frac) < Math.abs(best - frac)) best = f;
  return Math.max(0.25, round2(whole + best));
}

/** `small` (in a unit `per` times smaller) as a kitchen fraction of the bigger unit, when it lands on one within a
 *  twentieth of the small unit. */
function exactKitchen(small: number, per: number): number | null {
  const v = small / per;
  const whole = Math.floor(v);
  const frac = v - whole;
  let best = 0;
  for (const f of FRACTIONS) if (Math.abs(f - frac) < Math.abs(best - frac)) best = f;
  const exact = whole + best;
  return exact > 0 && Math.abs(exact - v) * per < 0.05 ? round2(exact) : null;
}

function upFromTbsp(v: number): { amount: number; unit: Unit } {
  const cups = v >= 4 ? exactKitchen(v, 16) : null;
  return cups !== null ? { amount: cups, unit: "cup" } : { amount: kitchen(v), unit: "tbsp" };
}

/** One amount times `factor`, rounded the way a US kitchen reads it; the unit may move up. */
export function scaleQuantity(amount: number | null, unit: Unit, factor: number): { amount: number | null; unit: Unit } {
  if (amount === null || unit === "pinch" || unit === "to_taste") return { amount, unit };
  const v = amount * factor;
  switch (unit) {
    case "count":
    case "can":
      return { amount: Math.max(0.5, roundTo(v, 2)), unit };
    case "clove":
      return { amount: Math.max(1, Math.round(v)), unit };
    case "tsp": {
      const cups = v >= 12 ? exactKitchen(v, 48) : null;
      if (cups !== null) return { amount: cups, unit: "cup" };
      const tbsp = v >= 3 ? roundTo(v / 3, 4) : null;
      if (tbsp !== null && Math.abs(tbsp - v / 3) < 1e-6) return { amount: tbsp, unit: "tbsp" };
      return { amount: kitchen(v), unit };
    }
    case "tbsp":
      return upFromTbsp(v);
    case "cup":
      return { amount: kitchen(v), unit };
    case "fl_oz": {
      const cups = v >= 8 ? exactKitchen(v, 8) : null;
      return cups !== null ? { amount: cups, unit: "cup" } : { amount: roundTo(v, 2), unit };
    }
    case "oz": {
      const lb = v >= 16 ? roundTo(v / 16, 4) : null;
      if (lb !== null && Math.abs(lb - v / 16) < 1e-6) return { amount: lb, unit: "lb" };
      return { amount: v < 4 ? roundTo(v, 2) : Math.round(v), unit };
    }
    case "lb":
      return { amount: Math.max(0.25, roundTo(v, 4)), unit };
    default:
      return { amount: v >= 100 ? Math.round(v / 5) * 5 : Math.max(1, Math.round(v)), unit };
  }
}

/** The scaled amount alone (its unit may have moved up: see `scaleQuantity`). */
export function scaleAmount(amount: number | null, unit: Unit, factor: number): number | null {
  return scaleQuantity(amount, unit, factor).amount;
}

export function scaleIngredient(i: Ingredient, factor: number): Ingredient {
  return { ...i, ...scaleQuantity(i.amount, i.unit, factor) };
}

/** A Recipe scaled for `people`, always from its base amounts (rescaling rounded amounts would drift). */
export function scaleRecipe(r: Recipe, people: number): ScaledRecipe {
  const base = r.baseServings > 0 ? r.baseServings : people;
  const factor = people / base;
  return { ...r, people, factor, ingredients: r.ingredients.map((i) => scaleIngredient(i, factor)) };
}
