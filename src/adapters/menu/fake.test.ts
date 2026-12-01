// The test-only Menu fake checks a Plan's tastes like the core's `Plan::check_tastes`.
import planJson from "../../data/fixtures/plan.json";
import type { Plan } from "../../contract";
import { proteinsFor } from "../../contract";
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
