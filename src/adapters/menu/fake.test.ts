// The test-only Menu fake checks a Plan's tastes like the core's `Plan::check_tastes`.
import planJson from "../../data/fixtures/plan.json";
import type { Plan } from "../../contract";
import { proteinsFor } from "../../contract";
import { createFakeAdapters } from "../fake";
import { createFakeStore } from "../fixtures";
import { createFakeMenuAdapter } from "./fake";

const base = planJson as Plan;

test("a taste is on one list once, and proteins follow the diet", async () => {
  const menu = createFakeMenuAdapter(createFakeStore());
  await expect(menu.savePlan(base)).resolves.toEqual(base);
  const thai = { kind: "cuisine", option: "thai" } as const;
  await expect(menu.savePlan({ ...base, tastes: { likes: [thai], dislikes: [thai] } })).rejects.toMatchObject({ code: "invalid" });
  const chicken = { kind: "protein", option: "chicken" } as const;
  await expect(menu.savePlan({ ...base, diet: "vegetarian", tastes: { likes: [chicken], dislikes: [] } })).rejects.toMatchObject({ code: "invalid" });
  await expect(menu.savePlan({ ...base, diet: null, tastes: { likes: [chicken], dislikes: [] } })).resolves.toBeTruthy();
});

test("protein options depend on the diet", () => {
  expect(proteinsFor("vegetarian")).toEqual(["tofu", "tempeh", "beans_and_lentils"]);
  expect(proteinsFor("pescatarian")).toEqual(["fish", "shellfish", "tofu", "tempeh", "beans_and_lentils"]);
  expect(proteinsFor(null)).toHaveLength(10);
});

test("disliking a protein the diet already excludes is fine", async () => {
  const menu = createFakeMenuAdapter(createFakeStore());
  const pork = { kind: "protein", option: "pork" } as const;
  await expect(menu.savePlan({ ...base, diet: "vegetarian", tastes: { likes: [], dislikes: [pork] } })).resolves.toBeTruthy();
});

test("goals and nutrition goals take up to 3 each, none twice, like the core", async () => {
  const menu = createFakeMenuAdapter(createFakeStore());
  await expect(menu.savePlan({ ...base, goals: ["save_money", "save_time", "eat_healthier", "waste_less_food"] })).rejects.toMatchObject({ code: "invalid" });
  await expect(menu.savePlan({ ...base, nutritionGoals: ["high_protein", "high_protein"] })).rejects.toMatchObject({ code: "invalid" });
  await expect(menu.savePlan({ ...base, goals: [], nutritionGoals: ["high_protein", "high_fiber", "lower_sodium"] })).resolves.toBeTruthy();
});

test("Menu badges follow the Plan's nutrition goals, and a Plan change brings the others back (#106)", async () => {
  const store = createFakeStore();
  const menu = createFakeMenuAdapter(store);
  const week = [...store.menus.keys()][0];
  const tacos = async () => (await menu.getMenu(week)).cards.find((c) => c.id === "r_sweet_potato_tacos")!.badges.map((b) => b.goal);
  await menu.savePlan({ ...base, nutritionGoals: ["high_protein"] });
  const before = await menu.getMenu(week);
  await menu.setPicks(week, before.picks.slice(0, 1));
  expect(await tacos()).toEqual(["high_protein"]);
  await menu.savePlan({ ...base, nutritionGoals: ["high_fiber", "high_protein"] });
  expect(await tacos()).toEqual(["high_fiber", "high_protein"]);
  // A swapped-in card's Recipe isn't written yet: no badges.
  await menu.swapCard(week, "r_sweet_potato_tacos");
  const swapped = (await menu.getMenu(week)).cards.find((c) => c.title === "Swapped Black Bean & Sweet Potato Tacos")!;
  expect(swapped.badges).toEqual([]);
});

test("Past weeks, Cookbook and Similar cards wear only the Plan's badges, like the Menu (#142)", async () => {
  const { menu, cookbook, recipe, store } = createFakeAdapters();
  await menu.savePlan({ ...base, nutritionGoals: ["high_protein"] });
  // The stored tacos card meets more goals than the Plan has, so a card that kept every badge would show them.
  const stored = [...store.menus.values()].flatMap((m) => m.cards).find((c) => c.id === "r_sweet_potato_tacos")!;
  expect(stored.badges.map((b) => b.goal)).toContain("high_fiber");
  const onlyPlan = (cards: { badges: { goal: string }[] }[]) => cards.flatMap((c) => c.badges.map((b) => b.goal)).every((g) => g === "high_protein");
  // The same cards as stored carry a badge outside the Plan, so the checks below would catch every badge kept.
  const storedCards = [...store.menus.values()].flatMap((m) => m.cards);
  const offPlanStored = (cards: { id: string }[]) => !onlyPlan(cards.map((c) => storedCards.find((s) => s.id === c.id)!));

  const past = (await menu.listPastWeeks()).flatMap((w) => w.picks);
  expect(past.length).toBeGreaterThan(0);
  expect(offPlanStored(past)).toBe(true);
  expect(onlyPlan(past)).toBe(true);

  await cookbook.save("r_sweet_potato_tacos");
  const kept = (await cookbook.list()).find((e) => e.card.id === "r_sweet_potato_tacos")!;
  expect(kept.card.badges.map((b) => b.goal)).toEqual(["high_protein"]);

  const ids = [...store.recipes.keys()];
  const alike = (await Promise.all(ids.map((id) => recipe.similar(id)))).flat();
  expect(alike.length).toBeGreaterThan(0);
  // No fixture Recipe is similar to the tacos, so this only checks the row stays on the Plan; Similar cards come from
  // the Cookbook fake's `cardOf`, checked above with the tacos.
  expect(onlyPlan(alike)).toBe(true);
});
