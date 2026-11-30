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
