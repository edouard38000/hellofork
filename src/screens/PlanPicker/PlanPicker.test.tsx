// The stepped Plan picker against the test-only fake adapters: the step in the URL, Back / Next, answers kept across a
// reload until Save, the exclusive "nothing to avoid" chip, three-state like / dislike rows, the diet-dependent protein
// list, editing a saved Plan from its summary, and saving.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { DIETS, GOALS } from "../../contract";
import { DRAFT_KEY, PlanPicker, STEPS, SUMMARY_STEP, limitMessage, proteinsLead, setTaste, splitAvoid, stepFromParam } from "./PlanPicker";

function renderPicker({ noPlan = false, fakes = createFakeAdapters() } = {}) {
  if (noPlan) fakes.store.plan = null;
  const view = render(
    <AdaptersProvider value={fakes}>
      <PlanPicker />
    </AdaptersProvider>,
  );
  return { fakes, ...view };
}

const next = () => fireEvent.click(screen.getByRole("button", { name: /^(Next|Skip)$/ }));
const back = () => fireEvent.click(screen.getByRole("button", { name: /Back/ }));
const onStep = async (n: number, title: string | RegExp) => {
  await waitFor(() => expect(location.hash).toBe(`#/plan?step=${STEPS[n - 1]}`));
  expect(await screen.findByRole("heading", { level: 1, name: title })).toBeInTheDocument();
  const bar = screen.getByRole("progressbar", { name: "Plan progress" });
  expect(bar).toHaveAttribute("aria-valuenow", String(n));
  // The bar fills step / total: one filled segment per step so far (#101).
  expect(bar.querySelectorAll(".plan__seg")).toHaveLength(SUMMARY_STEP);
  expect(bar.querySelectorAll(".plan__seg.is-done")).toHaveLength(n);
};

beforeEach(() => {
  sessionStorage.clear();
  location.hash = "#/plan";
});
afterEach(() => {
  location.hash = "";
  sessionStorage.clear();
});

test("a first Plan walks every step with Back / Next and saves, then goes to the Menu", async () => {
  const { fakes } = renderPicker({ noPlan: true });
  await onStep(1, "What should your Menu lean towards?");
  expect(screen.getByText(`Step 1 of ${SUMMARY_STEP}`)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Back/ })).toBeDisabled();
  // Meat & Veggies is preselected; one preference is required.
  const meat = screen.getByRole("button", { name: /Meat & Veggies/ });
  expect(meat).toHaveAttribute("aria-pressed", "true");
  fireEvent.click(meat);
  expect(screen.getByRole("button", { name: "Next" })).toBeDisabled();
  fireEvent.click(meat);
  fireEvent.click(screen.getByRole("button", { name: /Quick & Easy/ }));
  next();

  await onStep(2, "How many are you cooking for?");
  fireEvent.click(within(screen.getByRole("radiogroup", { name: "Number of people" })).getByRole("radio", { name: "4" }));
  fireEvent.click(within(screen.getByRole("radiogroup", { name: "Recipes per week" })).getByRole("radio", { name: "5" }));
  expect(screen.getByText("5 meals for 4 people per week · 20 servings")).toBeInTheDocument();
  next();

  // Every step after servings can be skipped: Next says "Skip" while it has no answer.
  await onStep(3, "What do you want from your dinners?");
  expect(screen.getByRole("button", { name: "Skip" })).toBeEnabled();
  fireEvent.click(screen.getByRole("button", { name: /Save money/ }));
  fireEvent.click(screen.getByRole("button", { name: /Save time/ }));
  next();

  // The reassurance screen says how each picked goal shapes the Menu.
  await onStep(4, "Your Menu will follow your goals");
  const assure = within(screen.getByRole("list", { name: "How your goals shape your Menu" }));
  expect(assure.getAllByRole("listitem")).toHaveLength(2);
  expect(assure.getByText(/cheaper ingredients/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Next" })).toBeEnabled();
  next();

  await onStep(5, "How do you eat?");
  expect(screen.getByRole("button", { name: "Skip" })).toBeEnabled();
  fireEvent.click(screen.getByRole("button", { name: /Vegetarian/ }));
  fireEvent.click(screen.getByRole("button", { name: /Pescatarian/ }));
  expect(screen.getByRole("button", { name: /Vegetarian/ })).toHaveAttribute("aria-pressed", "false");
  expect(screen.getByRole("button", { name: /Pescatarian/ })).toHaveAttribute("aria-pressed", "true");
  next();

  await onStep(6, "Anything to avoid?");
  expect(screen.getByText(/always check each recipe's ingredients/)).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Sesame" }));
  fireEvent.click(within(screen.getByRole("group", { name: "Common dislikes" })).getByRole("button", { name: "Cilantro" }));
  expect(screen.getByLabelText("Ingredients you don't eat")).toHaveValue("cilantro");
  fireEvent.change(screen.getByLabelText("Ingredients you don't eat"), { target: { value: "cilantro, okra" } });
  next();

  await onStep(7, "Any nutrition goals?");
  expect(screen.getByRole("button", { name: "Skip" })).toBeEnabled();
  fireEvent.click(screen.getByRole("button", { name: /High protein/ }));
  next();

  await onStep(8, "Which cuisines?");
  fireEvent.click(screen.getByRole("button", { name: "Like Thai" }));
  next();
  await onStep(9, "Which proteins?");
  fireEvent.click(screen.getByRole("button", { name: "Dislike Shellfish" }));
  next();
  await onStep(10, "What kinds of dishes?");
  expect(screen.getByRole("button", { name: "Skip" })).toBeInTheDocument();
  next();

  await onStep(11, "Here's your plan");
  const summary = within(screen.getByRole("region", { name: "Plan summary" }));
  expect(summary.getByText("5 meals for 4 people per week")).toBeInTheDocument();
  expect(summary.getByText("20")).toBeInTheDocument();
  expect(summary.getByText("Pescatarian")).toBeInTheDocument();
  expect(summary.getByText("Thai")).toBeInTheDocument();
  expect(summary.getByText("Shellfish")).toBeInTheDocument();
  expect(summary.getByText("Sesame, cilantro, okra")).toBeInTheDocument();
  expect(summary.getByText("Save money, Save time")).toBeInTheDocument();
  expect(summary.getByText("High protein")).toBeInTheDocument();
  // Nothing reached the core before Save.
  expect(fakes.store.plan).toBeNull();

  // "Select this plan" sits in the sticky bar, where Next was, so it is in view at any window height (#101).
  const select = screen.getByRole("button", { name: "Select this plan" });
  expect(select.closest(".plan__nav")).not.toBeNull();
  expect(screen.queryByRole("button", { name: /^(Next|Skip)$/ })).not.toBeInTheDocument();
  expect(summary.queryByRole("button", { name: "Select this plan" })).not.toBeInTheDocument();
  fireEvent.click(select);
  await waitFor(() => expect(location.hash).toBe("#/menu"));
  expect(fakes.store.plan).toEqual({
    preferences: ["meat_and_veggies", "quick_and_easy"],
    people: 4,
    recipesPerWeek: 5,
    avoidAllergens: ["sesame"],
    avoidIngredients: ["cilantro", "okra"],
    notes: "",
    diet: "pescatarian",
    tastes: { likes: [{ kind: "cuisine", option: "thai" }], dislikes: [{ kind: "protein", option: "shellfish" }] },
    goals: ["save_money", "save_time"],
    nutritionGoals: ["high_protein"],
  });
  expect(sessionStorage.getItem(DRAFT_KEY)).toBeNull();
});

test("preferences stop at 6", async () => {
  renderPicker({ noPlan: true });
  await onStep(1, "What should your Menu lean towards?");
  for (const l of [/^Veggie/, /Family Friendly/, /Fit & Wholesome/, /Quick & Easy/, /Pescatarian/]) fireEvent.click(screen.getByRole("button", { name: l }));
  expect(screen.getByRole("button", { name: /Pescatarian/ })).toHaveAttribute("aria-pressed", "true");
  expect(screen.getByRole("button", { name: /High Protein/ })).toHaveAttribute("aria-pressed", "false");
  expect(screen.getByRole("button", { name: /High Protein/ })).toBeDisabled();
});

test("answers survive Back, Next and a reload until the Plan is saved", async () => {
  const fakes = createFakeAdapters();
  fakes.store.plan = null;
  const first = renderPicker({ fakes });
  await onStep(1, "What should your Menu lean towards?");
  next();
  await onStep(2, "How many are you cooking for?");
  fireEvent.click(within(screen.getByRole("radiogroup", { name: "Number of people" })).getByRole("radio", { name: "6" }));
  next();
  await onStep(3, "What do you want from your dinners?");
  fireEvent.click(screen.getByRole("button", { name: /Eat healthier/ }));
  next();
  await onStep(4, "Your Menu will follow your goals");
  next();
  await onStep(5, "How do you eat?");
  fireEvent.click(screen.getByRole("button", { name: /Flexitarian/ }));

  // Reload on step 5: same step, same answers.
  first.unmount();
  renderPicker({ fakes });
  await onStep(5, "How do you eat?");
  expect(screen.getByRole("button", { name: /Flexitarian/ })).toHaveAttribute("aria-pressed", "true");
  back();
  await onStep(4, "Your Menu will follow your goals");
  back();
  await onStep(3, "What do you want from your dinners?");
  expect(screen.getByRole("button", { name: /Eat healthier/ })).toHaveAttribute("aria-pressed", "true");
  back();
  await onStep(2, "How many are you cooking for?");
  expect(within(screen.getByRole("radiogroup", { name: "Number of people" })).getByRole("radio", { name: "6" })).toHaveAttribute("aria-checked", "true");
  next();
  await onStep(3, "What do you want from your dinners?");
  next();
  await onStep(4, "Your Menu will follow your goals");
  next();
  await onStep(5, "How do you eat?");
  expect(screen.getByRole("button", { name: /Flexitarian/ })).toHaveAttribute("aria-pressed", "true");
  expect(fakes.store.plan).toBeNull();
});

test("'Nothing to avoid' clears the other answers and any of them clears it", async () => {
  location.hash = "#/plan?step=avoid";
  renderPicker({ noPlan: true });
  await onStep(6, "Anything to avoid?");
  const nothing = screen.getByRole("button", { name: "Nothing to avoid" });
  const field = screen.getByLabelText("Ingredients you don't eat");
  fireEvent.click(screen.getByRole("button", { name: "Milk" }));
  fireEvent.click(screen.getByRole("button", { name: "Pork" }));
  fireEvent.click(nothing);
  expect(nothing).toHaveAttribute("aria-pressed", "true");
  expect(screen.getByRole("button", { name: "Milk" })).toHaveAttribute("aria-pressed", "false");
  expect(screen.getByRole("button", { name: "Pork" })).toHaveAttribute("aria-pressed", "false");
  expect(field).toHaveValue("");

  fireEvent.click(screen.getByRole("button", { name: "Eggs" }));
  expect(nothing).toHaveAttribute("aria-pressed", "false");
  fireEvent.click(nothing);
  fireEvent.change(field, { target: { value: "liver" } });
  expect(nothing).toHaveAttribute("aria-pressed", "false");
  fireEvent.click(nothing);
  fireEvent.click(screen.getByRole("button", { name: "Mushrooms" }));
  expect(nothing).toHaveAttribute("aria-pressed", "false");
  expect(field).toHaveValue("mushrooms");
  // Tapping a quick chip again takes it back out of the list.
  fireEvent.click(screen.getByRole("button", { name: "Mushrooms" }));
  expect(field).toHaveValue("");
});

test("like and dislike are exclusive, and tapping the active one returns to neutral", async () => {
  location.hash = "#/plan?step=cuisines";
  renderPicker({ noPlan: true });
  await onStep(8, "Which cuisines?");
  const like = screen.getByRole("button", { name: "Like Korean" });
  const dislike = screen.getByRole("button", { name: "Dislike Korean" });
  fireEvent.click(like);
  expect(like).toHaveAttribute("aria-pressed", "true");
  fireEvent.click(dislike);
  expect(like).toHaveAttribute("aria-pressed", "false");
  expect(dislike).toHaveAttribute("aria-pressed", "true");
  fireEvent.click(dislike);
  expect(dislike).toHaveAttribute("aria-pressed", "false");
  expect(like).toHaveAttribute("aria-pressed", "false");

  const t = { kind: "cuisine", option: "korean" } as const;
  expect(setTaste(setTaste({ likes: [], dislikes: [] }, t, "like"), t, "dislike")).toEqual({ likes: [], dislikes: [t] });
});

test("the protein list follows the diet answer, and a diet change drops proteins it rules out", async () => {
  // The saved Plan is flexitarian and dislikes lamb.
  location.hash = "#/plan?step=proteins";
  renderPicker();
  await onStep(9, "Which proteins?");
  const proteins = () =>
    within(screen.getByRole("list", { name: "Proteins" }))
      .getAllByRole("listitem")
      .map((li) => li.querySelector(".taste__label")?.textContent);
  expect(proteins()).toContain("Lamb");
  expect(screen.getByRole("button", { name: "Dislike Lamb" })).toHaveAttribute("aria-pressed", "true");

  back();
  await onStep(8, "Which cuisines?");
  back();
  await onStep(7, "Any nutrition goals?");
  back();
  await onStep(6, "Anything to avoid?");
  back();
  await onStep(5, "How do you eat?");
  fireEvent.click(screen.getByRole("button", { name: /Vegetarian/ }));
  next();
  await onStep(6, "Anything to avoid?");
  next();
  await onStep(7, "Any nutrition goals?");
  next();
  await onStep(8, "Which cuisines?");
  next();
  await onStep(9, "Which proteins?");
  expect(proteins()).toEqual(["Tofu", "Tempeh", "Beans & lentils"]);

  location.hash = "#/plan?step=summary";
  await onStep(SUMMARY_STEP, "Your plan");
  const summary = within(screen.getByRole("region", { name: "Plan summary" }));
  expect(summary.getByText("Vegetarian")).toBeInTheDocument();
  expect(summary.queryByText(/Lamb/)).not.toBeInTheDocument();
});

test("editing a saved Plan opens on the summary with every answer, and saves it", async () => {
  const { fakes } = renderPicker();
  await onStep(SUMMARY_STEP, "Your plan");
  const summary = within(screen.getByRole("region", { name: "Plan summary" }));
  expect(summary.getByText("3 meals for 2 people per week")).toBeInTheDocument();
  expect(summary.getByText("6")).toBeInTheDocument();
  expect(summary.getByText("Meat & Veggies, Quick & Easy")).toBeInTheDocument();
  expect(summary.getByText("Flexitarian")).toBeInTheDocument();
  expect(summary.getByText("Mexican, Bowls")).toBeInTheDocument();
  expect(summary.getByText("Lamb")).toBeInTheDocument();
  expect(summary.getByText("Peanuts, mushrooms")).toBeInTheDocument();
  expect(summary.getByText("Save money, Save time")).toBeInTheDocument();
  expect(summary.getByText("High protein, High fiber")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /^(Next|Skip)$/ })).not.toBeInTheDocument();

  // "Change" goes to that step with the answer filled in.
  fireEvent.click(summary.getByRole("link", { name: "Change avoid" }));
  await onStep(6, "Anything to avoid?");
  expect(screen.getByRole("button", { name: "Peanuts" })).toHaveAttribute("aria-pressed", "true");
  expect(screen.getByRole("button", { name: "Mushrooms" })).toHaveAttribute("aria-pressed", "true");
  fireEvent.click(screen.getByRole("button", { name: "Soy" }));
  location.hash = "#/plan?step=summary";
  await onStep(SUMMARY_STEP, "Your plan");

  const saved = structuredClone(fakes.store.plan);
  fireEvent.click(screen.getByRole("button", { name: "Save plan" }));
  await waitFor(() => expect(location.hash).toBe("#/menu"));
  expect(fakes.store.plan).toEqual({ ...saved, avoidAllergens: ["peanuts", "soy"] });
});

test("the nav link to the picker (no step) goes back to the summary and keeps the unsaved answers", async () => {
  const fakes = createFakeAdapters();
  const first = renderPicker({ fakes });
  await onStep(SUMMARY_STEP, "Your plan");
  location.hash = "#/plan?step=size";
  await onStep(2, "How many are you cooking for?");
  fireEvent.click(within(screen.getByRole("radiogroup", { name: "Number of people" })).getByRole("radio", { name: "4" }));
  location.hash = "#/plan";
  await onStep(SUMMARY_STEP, "Your plan");
  expect(screen.getByText("3 meals for 4 people per week")).toBeInTheDocument();
  // And a reload there still has them.
  first.unmount();
  renderPicker({ fakes });
  await onStep(SUMMARY_STEP, "Your plan");
  expect(screen.getByText("3 meals for 4 people per week")).toBeInTheDocument();
});

test("a draft of another shape is dropped, not trusted", async () => {
  sessionStorage.setItem(DRAFT_KEY, JSON.stringify({ plan: { preferences: ["veggie"] } }));
  location.hash = "#/plan?step=cuisines";
  renderPicker();
  await onStep(8, "Which cuisines?");
  expect(screen.getByRole("button", { name: "Like Mexican" })).toHaveAttribute("aria-pressed", "true");
});

test("a draft from before goals keeps its answers, with no goals picked (#106)", async () => {
  sessionStorage.setItem(
    DRAFT_KEY,
    JSON.stringify({ plan: { preferences: ["veggie"], people: 2, recipesPerWeek: 3, diet: null, tastes: { likes: [], dislikes: [] }, avoidAllergens: [], avoidIngredients: [], notes: "" }, avoidText: "" }),
  );
  location.hash = "#/plan?step=goals";
  renderPicker({ noPlan: true });
  await onStep(3, "What do you want from your dinners?");
  for (const g of GOALS) expect(screen.getByRole("button", { name: new RegExp(g.label) })).toHaveAttribute("aria-pressed", "false");
  next();
  await onStep(5, "How do you eat?");
});

test("the proteins step's lead reads as a sentence for every diet and for none (#101)", async () => {
  expect(proteinsLead(null)).toBe("Like the ones you want more of, dislike the ones to leave out. Tap again to undo.");
  const first: Record<string, string> = {
    everything: "Every protein is on your Plan.",
    flexitarian: "Your flexitarian Plan cooks mostly plant proteins, with meat or fish now and then.",
    pescatarian: "The fish, seafood and plant proteins your pescatarian Plan cooks with.",
    vegetarian: "The plant proteins your vegetarian Plan cooks with.",
  };
  for (const d of DIETS) {
    const lead = proteinsLead(d.id);
    expect(lead).toBe(`${first[d.id]} Like the ones you want more of, dislike the ones to leave out. Tap again to undo.`);
    // Never the diet's label pasted into the sentence ("The ones a i eat everything Plan cooks with").
    expect(lead).not.toContain(`a ${d.label.toLowerCase()} Plan`);
  }

  // On screen: the lead follows the diet answer.
  const fakes = createFakeAdapters();
  fakes.store.plan = null;
  renderPicker({ fakes });
  await onStep(1, "What should your Menu lean towards?");
  next();
  await onStep(2, "How many are you cooking for?");
  next();
  // Skip on the goals step passes the reassurance screen by.
  await onStep(3, "What do you want from your dinners?");
  next();
  await onStep(5, "How do you eat?");
  fireEvent.click(screen.getByRole("button", { name: /I eat everything/ }));
  next();
  for (const n of [6, 7, 8]) {
    await waitFor(() => expect(location.hash).toBe(`#/plan?step=${STEPS[n - 1]}`));
    next();
  }
  await onStep(9, "Which proteins?");
  const step = within(screen.getByRole("region", { name: "Which proteins?" }));
  expect(step.getByText(proteinsLead("everything"))).toBeInTheDocument();
  expect(step.queryByText(/i eat everything/i)).not.toBeInTheDocument();
});

test("goals and nutrition goals stop at 3 with the limit message; Skip and Back pass the reassurance screen by", async () => {
  const { fakes } = renderPicker({ noPlan: true });
  await onStep(1, "What should your Menu lean towards?");
  // The bar has one segment per step: 11 with the goals steps.
  expect(SUMMARY_STEP).toBe(11);
  expect(screen.getByText("Step 1 of 11")).toBeInTheDocument();
  next();
  await onStep(2, "How many are you cooking for?");
  next();

  await onStep(3, "What do you want from your dinners?");
  expect(screen.getAllByRole("button", { pressed: false }).filter((b) => b.classList.contains("pref"))).toHaveLength(GOALS.length);
  expect(screen.queryByText(limitMessage("goals"))).not.toBeInTheDocument();
  for (const g of [/Eat healthier/, /Save money/, /Cook as a family/]) fireEvent.click(screen.getByRole("button", { name: g }));
  // A 4th is refused with the limit message, and nothing changes.
  fireEvent.click(screen.getByRole("button", { name: /Waste less food/ }));
  expect(screen.getByRole("status")).toHaveTextContent("You can pick up to 3 goals. Unpick one to choose another.");
  expect(screen.getByRole("button", { name: /Waste less food/ })).toHaveAttribute("aria-pressed", "false");
  // Unpicking one makes room, and the message goes.
  fireEvent.click(screen.getByRole("button", { name: /Eat healthier/ }));
  expect(screen.queryByText(limitMessage("goals"))).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: /Waste less food/ }));
  expect(screen.getByRole("button", { name: /Waste less food/ })).toHaveAttribute("aria-pressed", "true");
  next();
  await onStep(4, "Your Menu will follow your goals");
  const assure = within(screen.getByRole("list", { name: "How your goals shape your Menu" }));
  expect(assure.getAllByRole("listitem").map((li) => li.querySelector("strong")?.textContent)).toEqual(["Save money", "Cook as a family", "Waste less food"]);

  // Nutrition goals: the same limit.
  location.hash = "#/plan?step=nutrition_goals";
  await onStep(7, "Any nutrition goals?");
  for (const g of [/High protein/, /Calorie smart/, /Lower carb/]) fireEvent.click(screen.getByRole("button", { name: g }));
  fireEvent.click(screen.getByRole("button", { name: /High fiber/ }));
  expect(screen.getByRole("status")).toHaveTextContent("You can pick up to 3 nutrition goals. Unpick one to choose another.");
  expect(screen.getByRole("button", { name: /High fiber/ })).toHaveAttribute("aria-pressed", "false");

  // Clearing the goals: Skip on the goals step goes straight to the diet step, and Back from it returns.
  location.hash = "#/plan?step=goals";
  await onStep(3, "What do you want from your dinners?");
  for (const g of [/Save money/, /Cook as a family/, /Waste less food/]) fireEvent.click(screen.getByRole("button", { name: g }));
  expect(screen.getByRole("button", { name: "Skip" })).toBeEnabled();
  next();
  await onStep(5, "How do you eat?");
  back();
  await onStep(3, "What do you want from your dinners?");

  location.hash = "#/plan?step=summary";
  await onStep(SUMMARY_STEP, "Here's your plan");
  const summary = within(screen.getByRole("region", { name: "Plan summary" }));
  expect(summary.getByText("High protein, Calorie smart, Lower carb")).toBeInTheDocument();
  expect(summary.getByRole("link", { name: "Change goals" })).toHaveAttribute("href", "#/plan?step=goals");
  expect(summary.getByRole("link", { name: "Change nutrition goals" })).toHaveAttribute("href", "#/plan?step=nutrition_goals");
  fireEvent.click(screen.getByRole("button", { name: "Select this plan" }));
  await waitFor(() => expect(fakes.store.plan?.nutritionGoals).toEqual(["high_protein", "calorie_smart", "lower_carb"]));
  expect(fakes.store.plan?.goals).toEqual([]);
});

test("splits the avoid list on commas and lines", () => {
  expect(splitAvoid(" cilantro, pork ,\nno mushrooms,, ")).toEqual(["cilantro", "pork", "no mushrooms"]);
});

test("the size step and the summary show the plan's typical week as a Price estimate (#107)", async () => {
  location.hash = "#/plan?step=size";
  renderPicker();
  await onStep(2, "How many are you cooking for?");
  // 2 people × 3 recipes × the core's typical $3.15 a serving.
  expect(await screen.findByText("About $18.90 a week · $3.15 per serving · estimate")).toBeInTheDocument();
  expect(screen.getAllByText(/Instacart shows the real total\./).length).toBeGreaterThan(0);
  fireEvent.click(within(screen.getByRole("radiogroup", { name: "Number of people" })).getByRole("radio", { name: "4" }));
  expect(await screen.findByText("About $37.80 a week · $3.15 per serving · estimate")).toBeInTheDocument();

  location.hash = "#/plan?step=summary";
  await onStep(SUMMARY_STEP, "Your plan");
  const summary = within(screen.getByRole("region", { name: "Plan summary" }));
  expect(summary.getByText("$37.80 a week · $3.15 per serving · estimate")).toBeInTheDocument();
});

test("an old numbered link opens the step it was written for, by name (#142)", async () => {
  // The 8-step picker before goals (#106): 3 was the diet step, 5 the cuisines, 8 the summary.
  expect(stepFromParam("3")).toBe(STEPS.indexOf("diet") + 1);
  expect(stepFromParam("5")).toBe(STEPS.indexOf("cuisines") + 1);
  expect(stepFromParam("8")).toBe(SUMMARY_STEP);
  expect(stepFromParam("10")).toBe(STEPS.indexOf("dish_types") + 1);
  expect(stepFromParam("12")).toBe(SUMMARY_STEP);
  expect(stepFromParam("goals")).toBe(3);
  for (const bad of [null, "0", "-1", "2.5", "nope"]) expect(stepFromParam(bad)).toBeNull();

  location.hash = "#/plan?step=3";
  renderPicker();
  await onStep(5, "How do you eat?");
  // Back goes to the step before diet in today's picker, by name.
  back();
  await waitFor(() => expect(location.hash).toMatch(/^#\/plan\?step=(goals|goals_reassurance)$/));
});
