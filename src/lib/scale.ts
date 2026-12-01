import type { Ingredient, Recipe, ScaledRecipe, Unit } from "../contract";

// Mirror of the core's scaler and unit ladder (crates/hellofork-core/src/recipes/scale.rs, `kitchen_amount`),
// which `recipe.scale` and the Box answer with and is the source of truth; this copy serves the test fakes. Keep
// the rules the same: src/data/fixtures/scaling-cases.json runs against both (tests/it/scaling_cases.rs and
// lib.test.ts), so a change to one without the other fails a suite. The unit depends only on how much there is,
// so it never goes back down as servings go up: volume under 1 tbsp in tsp (¼ ⅓ ½ ⅔ ¾, at least ¼), up to under
// ¼ cup in tbsp to the quarter, then cups (¼ ⅓ ½ ⅔ ¾), each step taken on the amount rounded in the smaller unit;
// weight under 1 lb in oz (quarter under 1 oz, else half: a stated 4½ oz reads 4½ oz), then lb to the quarter;
// counts and cans to the half, cloves to the whole; g and ml to the whole, to 5 from 100. Pinches and "to taste"
// stay.

const FRACTIONS = [0, 0.25, 1 / 3, 0.5, 2 / 3, 0.75, 1];
const round2 = (v: number) => Math.round(v * 100) / 100;
const roundTo = (v: number, steps: number) => Math.round(v * steps) / steps;

/** Nearest whole-plus-kitchen-fraction, at least ¼; a tie goes to the smaller. */
function kitchen(v: number): number {
  const whole = Math.floor(v);
  const frac = v - whole;
  let best = 0;
  for (const f of FRACTIONS) if (Math.abs(f - frac) < Math.abs(best - frac)) best = f;
  return Math.max(0.25, round2(whole + best));
}

const TSP_IN: Partial<Record<Unit, number>> = { tsp: 1, tbsp: 3, fl_oz: 6, cup: 48 };
const OZ_IN: Partial<Record<Unit, number>> = { oz: 1, lb: 16 };

function volume(tsp: number): { amount: number; unit: Unit } {
  const inTsp = kitchen(tsp);
  if (inTsp < 3) return { amount: inTsp, unit: "tsp" };
  const inTbsp = roundTo(tsp / 3, 4);
  if (inTbsp < 4) return { amount: inTbsp, unit: "tbsp" };
  return { amount: kitchen(tsp / 48), unit: "cup" };
}

function weight(oz: number): { amount: number; unit: Unit } {
  const inOz = oz < 1 ? Math.max(0.25, roundTo(oz, 4)) : roundTo(oz, 2);
  if (inOz < 16) return { amount: inOz, unit: "oz" };
  return { amount: roundTo(oz / 16, 4), unit: "lb" };
}

/** The unit ladder: an amount of `unit`, rounded and named the way a US kitchen reads it. */
export function kitchenAmount(amount: number, unit: Unit): { amount: number; unit: Unit } {
  const v = Math.round(amount * 1e6) / 1e6;
  const tsp = TSP_IN[unit];
  if (tsp !== undefined) return volume(v * tsp);
  const oz = OZ_IN[unit];
  if (oz !== undefined) return weight(v * oz);
  switch (unit) {
    case "pinch":
    case "to_taste":
      return { amount: v, unit };
    case "count":
    case "can":
      return { amount: Math.max(0.5, roundTo(v, 2)), unit };
    case "clove":
      return { amount: Math.max(1, Math.round(v)), unit };
    default:
      return { amount: v >= 100 ? Math.round(v / 5) * 5 : Math.max(1, Math.round(v)), unit };
  }
}

/** One amount times `factor`, read through the unit ladder. Pinches and "to taste" stay. */
export function scaleQuantity(amount: number | null, unit: Unit, factor: number): { amount: number | null; unit: Unit } {
  if (amount === null || unit === "pinch" || unit === "to_taste") return { amount, unit };
  return kitchenAmount(amount * factor, unit);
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
