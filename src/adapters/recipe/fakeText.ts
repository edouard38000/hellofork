// TEST-ONLY (ticket #109): the fake RecipeAdapter's `shareText`. The core's `recipes::text` is the source of truth;
// its output for the shared cases (src/data/fixtures/recipe-text-cases.json, checked in tests/it/recipe_text.rs) is
// what the fake answers for them. Any other Recipe or servings gets this mirror of the core's layout, whose step text
// isn't rescaled (the fakes' scaler leaves steps alone); src/adapters/adapters.test.ts checks the mirror against
// the base-servings case.
import type { Ingredient, ScaledRecipe } from "../../contract";
import casesJson from "../../data/fixtures/recipe-text-cases.json";
import { formatAmount } from "../../lib/format";

export const RECIPE_TEXT_CASES = casesJson as { recipeId: string; people: number; text: string }[];

function line(i: Ingredient): string {
  const note = i.note?.trim() ? `, ${i.note.trim()}` : "";
  if (i.amount === null || i.unit === "to_taste") return `${i.name.trim()}, to taste${note}`;
  return `${formatAmount(i.amount, i.unit)} ${i.name.trim()}${note}`;
}

/** The core's Recipe text layout over a Recipe scaled by the fakes. */
export function mirrorRecipeText(r: ScaledRecipe): string {
  let out = `${r.title.trim()}\n`;
  if (r.subtitle.trim()) out += `${r.subtitle.trim()}\n`;
  out += `\nServes ${r.people}\n`;
  const lists: [string, Ingredient[]][] = [
    ["Ingredients", r.ingredients.filter((i) => !i.pantry)],
    ["Pantry items", r.ingredients.filter((i) => i.pantry)],
  ];
  for (const [heading, list] of lists) {
    if (!list.length) continue;
    out += `\n${heading}\n`;
    for (const i of list) out += `- ${line(i)}\n`;
  }
  if (r.steps.length) {
    out += "\nSteps\n";
    r.steps.forEach((s, n) => {
      if (n > 0) out += "\n";
      const text = s.text.replaceAll("**", "").trim();
      const title = s.title?.trim();
      out += title ? `${s.index}. ${title}\n${text}\n` : `${s.index}. ${text}\n`;
    });
  }
  return out;
}

/** The shared case's text when there is one, else the mirror. */
export function fakeRecipeText(r: ScaledRecipe): string {
  return RECIPE_TEXT_CASES.find((c) => c.recipeId === r.id && c.people === r.people)?.text ?? mirrorRecipeText(r);
}
