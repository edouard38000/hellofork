import { describe, expect, it } from "vitest";
import type { Recipe, Unit } from "../contract";
import recipesJson from "../data/fixtures/recipes.json";
import scalingCasesJson from "../data/fixtures/scaling-cases.json";
import { formatAmount, minutesLabel, num, sourceHost } from "./format";
import { href, parseRoute } from "./router";
import { kitchenAmount, scaleAmount, scaleQuantity, scaleRecipe } from "./scale";

const recipes = recipesJson as Recipe[];

interface ScalingCase {
  amount: number | null;
  unit: Unit;
  baseServings: number;
  people: number;
  expected: { amount: number | null; unit: Unit };
}
const scalingCases = scalingCasesJson as ScalingCase[];

describe("format", () => {
  it("reads amounts the way a US cook does", () => {
    expect(formatAmount(12, "oz")).toBe("12 oz");
    expect(formatAmount(1.5, "tbsp")).toBe("1½ tbsp");
    expect(formatAmount(0.25, "tsp")).toBe("¼ tsp");
    expect(formatAmount(2, "cup")).toBe("2 cups");
    expect(formatAmount(3, "clove")).toBe("3 cloves");
    expect(formatAmount(2, "count")).toBe("2");
    expect(formatAmount(1, "pinch")).toBe("a pinch");
    expect(formatAmount(null, "to_taste")).toBe("to taste");
    expect(formatAmount(2, "fl_oz")).toBe("2 fl oz");
  });
  it("prints fractions and times", () => {
    expect(num(0.75)).toBe("¾");
    expect(num(2.4)).toBe("2.4");
    expect(num(0.67)).toBe("⅔");
    expect(num(1.33)).toBe("1⅓");
    expect(num(0.12)).toBe("0.12");
    expect(minutesLabel(35)).toBe("35 min");
    expect(minutesLabel(70)).toBe("1 h 10 min");
  });
  it("names the video's site", () => {
    expect(sourceHost("https://www.youtube.com/shorts/abc")).toBe("YouTube");
    expect(sourceHost("https://www.instagram.com/reel/x")).toBe("Instagram");
    expect(sourceHost("not a url")).toBeNull();
  });
});

describe("scale", () => {
  it("rounds to kitchen steps by unit", () => {
    expect(scaleAmount(1, "tbsp", 1.5)).toBe(1.5);
    expect(scaleAmount(1, "tsp", 1.3)).toBe(1.33);
    expect(scaleAmount(3, "clove", 1.5)).toBe(5);
    expect(scaleAmount(1, "count", 0.4)).toBe(0.5);
    expect(scaleAmount(10, "oz", 1.5)).toBe(15);
    expect(scaleAmount(240, "g", 1.5)).toBe(360);
    expect(scaleAmount(1, "pinch", 3)).toBe(1);
    expect(scaleAmount(null, "to_taste", 3)).toBeNull();
  });
  it("climbs one unit ladder by how much there is, like the core", () => {
    expect(scaleQuantity(1, "tsp", 3)).toEqual({ amount: 1, unit: "tbsp" });
    expect(scaleQuantity(2, "tsp", 2)).toEqual({ amount: 1.25, unit: "tbsp" });
    expect(scaleQuantity(1, "tbsp", 0.5)).toEqual({ amount: 1.5, unit: "tsp" });
    expect(scaleQuantity(2.9, "tsp", 1)).toEqual({ amount: 1, unit: "tbsp" });
    expect(scaleQuantity(2, "tsp", 8)).toEqual({ amount: 0.33, unit: "cup" });
    expect(scaleQuantity(2.75, "tbsp", 1.5)).toEqual({ amount: 0.25, unit: "cup" });
    expect(scaleQuantity(2, "tbsp", 2)).toEqual({ amount: 0.25, unit: "cup" });
    expect(scaleQuantity(2, "tbsp", 3)).toEqual({ amount: 0.33, unit: "cup" });
    expect(scaleQuantity(0.1, "cup", 1)).toEqual({ amount: 1.5, unit: "tbsp" });
    expect(scaleQuantity(12, "oz", 2)).toEqual({ amount: 1.5, unit: "lb" });
    expect(scaleQuantity(12, "oz", 1.5)).toEqual({ amount: 1.25, unit: "lb" });
    expect(scaleQuantity(10, "oz", 2)).toEqual({ amount: 1.25, unit: "lb" });
    expect(scaleQuantity(1, "lb", 0.5)).toEqual({ amount: 8, unit: "oz" });
    expect(scaleQuantity(4, "fl_oz", 2)).toEqual({ amount: 1, unit: "cup" });
    expect(scaleQuantity(1, "fl_oz", 1)).toEqual({ amount: 2, unit: "tbsp" });
    expect(scaleQuantity(0.75, "cup", 1.5)).toEqual({ amount: 1, unit: "cup" });
    // The Box's "7⅓ tbsp" of oil reads ½ cup.
    expect(kitchenAmount(22 / 3, "tbsp")).toEqual({ amount: 0.5, unit: "cup" });
    expect(kitchenAmount(20, "oz")).toEqual(kitchenAmount(1.25, "lb"));
  });
  it("keeps a stated half ounce under 1 lb", () => {
    expect(scaleQuantity(4.5, "oz", 1)).toEqual({ amount: 4.5, unit: "oz" });
    expect(scaleQuantity(9.5, "oz", 1)).toEqual({ amount: 9.5, unit: "oz" });
    expect(scaleQuantity(9.5, "oz", 1.5)).toEqual({ amount: 14.5, unit: "oz" });
  });
  // The same file runs through the core's scaler (crates/hellofork-core/tests/it/scaling_cases.rs).
  it("reads every shared scaling case as the core does", () => {
    expect(scalingCases.length).toBeGreaterThanOrEqual(40);
    const failed = scalingCases.flatMap((c) => {
      const got = scaleQuantity(c.amount, c.unit, c.people / c.baseServings);
      const same =
        got.unit === c.expected.unit &&
        (got.amount === null || c.expected.amount === null
          ? got.amount === c.expected.amount
          : Math.abs(got.amount - c.expected.amount) < 1e-9);
      return same ? [] : [`${c.amount} ${c.unit} for ${c.baseServings} at ${c.people}: got ${got.amount} ${got.unit}`];
    });
    expect(failed).toEqual([]);
  });
  it("never steps a unit back down as servings go up", () => {
    const rung: Partial<Record<string, number>> = { tsp: 0, oz: 0, tbsp: 1, lb: 1, cup: 2 };
    const small: Partial<Record<string, number>> = { tsp: 1, tbsp: 3, cup: 48, oz: 1, lb: 16 };
    for (const unit of ["tsp", "tbsp", "cup", "fl_oz", "oz", "lb"] as const) {
      for (const base of [1, 2, 4]) {
        for (let q = 1; q <= 160; q++) {
          let last: { amount: number | null; unit: string } | null = null;
          for (const people of [2, 3, 4, 6]) {
            const got = scaleQuantity(q / 4, unit, people / base);
            if (last) {
              expect(rung[got.unit]!).toBeGreaterThanOrEqual(rung[last.unit]!);
              expect(got.amount! * small[got.unit]!).toBeGreaterThanOrEqual(last.amount! * small[last.unit]! - 1e-9);
            }
            last = got;
          }
        }
      }
    }
  });
  it("scales a fixture Recipe from its base amounts", () => {
    const r = recipes[0];
    const four = scaleRecipe(r, 4);
    expect(four.factor).toBe(4 / r.baseServings);
    expect(four.people).toBe(4);
    const first = r.ingredients.find((i) => i.unit === "oz")!;
    expect(four.ingredients.find((i) => i.id === first.id)!.amount).toBe(scaleAmount(first.amount, "oz", four.factor));
    expect(scaleRecipe(r, r.baseServings).ingredients.find((i) => i.id === first.id)!.amount).toBe(first.amount);
    const tsp = { ...r, ingredients: [{ id: "t", name: "Salt", amount: 0.25, unit: "tsp" as const, pantry: true, note: null }] };
    expect(scaleRecipe(tsp, 6).ingredients[0].amount).toBe(0.75);
  });
});

describe("router", () => {
  it("round-trips every route shape", () => {
    for (const r of [
      { screen: "menu" },
      { screen: "menu", week: "2026-W49" },
      { screen: "recipe", id: "r_honey_garlic_chicken", week: "2026-W49" },
      { screen: "cook", id: "r_honey_garlic_chicken" },
      { screen: "box", week: "2026-W50" },
      { screen: "settings" },
      { screen: "past-weeks" },
    ] as const) {
      expect(parseRoute(href(r))).toEqual(r);
    }
  });
  it("sends unknown or broken links to the Menu", () => {
    expect(parseRoute("")).toEqual({ screen: "menu" });
    expect(parseRoute("#/nope")).toEqual({ screen: "menu" });
    expect(parseRoute("#/recipe")).toEqual({ screen: "menu" });
  });
});
