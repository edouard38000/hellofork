import type { Recipe, Unit } from "../contract";
import { formatAmount } from "./format";
import { scaleRecipe } from "./scale";

// The whole-Recipe scaling tables (crates/hellofork-core/tests/fixtures/scaling/*.json, HelloFork's own test
// Recipes) through the front end's mirror (`scaleRecipe`) and `formatAmount`. The core runs the same files
// (tests/it/scaling.rs), so the two scalers can't drift apart. Step text is scaled by the core alone (`recipe.scale`):
// its table is checked there.

interface Fixture {
  _comment: string;
  recipe: Recipe;
  expected: {
    people: number;
    ingredients: { id: string; amount: number | null; unit: Unit; label: string }[];
    steps: string[];
  }[];
}

const files = import.meta.glob<Fixture>("../../crates/hellofork-core/tests/fixtures/scaling/*.json", {
  eager: true,
  import: "default",
});
const fixtures = Object.entries(files).sort(([a], [b]) => a.localeCompare(b));

describe("whole-Recipe scaling fixture", () => {
  it("has HelloFork's own Recipes, base servings 2, with a table at 2, 3, 4 and 6", () => {
    expect(fixtures.length).toBeGreaterThanOrEqual(2);
    for (const [path, f] of fixtures) {
      expect(f._comment, path).toContain("HelloFork's own test data");
      expect(f.recipe.baseServings, path).toBe(2);
      expect(f.expected.map((t) => t.people), path).toEqual([2, 3, 4, 6]);
    }
  });

  it.each(fixtures)("%s matches the core's table through the mirror and formatAmount", (_path, f) => {
    for (const table of f.expected) {
      const scaled = scaleRecipe(f.recipe, table.people);
      const got = scaled.ingredients.map((i) => ({
        id: i.id,
        amount: i.amount,
        unit: i.unit,
        label: formatAmount(i.amount, i.unit),
      }));
      expect(got, `at ${table.people}`).toEqual(table.ingredients);
    }
  });

  it.each(fixtures)("%s never shows a blank amount", (_path, f) => {
    for (const people of [2, 3, 4, 6]) {
      for (const i of scaleRecipe(f.recipe, people).ingredients) {
        const label = formatAmount(i.amount, i.unit);
        expect(label.trim(), `${i.name} at ${people}`).not.toBe("");
        if (i.unit !== "to_taste") expect(i.amount, `${i.name} at ${people}`).toBeGreaterThan(0);
      }
    }
  });
});
