// The Recipe page against the test-only fake adapters (shared fixtures): the page's sections, step titles and
// "contains" marks (ticket #59), the people switch rescaling amounts, the "being written" state and the cooked mark.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import type { Recipe } from "../../contract";
import { RecipeScreen } from "./RecipeScreen";

const ID = "r_honey_garlic_chicken";

function renderRecipe(week?: string, fakes = createFakeAdapters()) {
  render(
    <AdaptersProvider value={fakes}>
      <RecipeScreen id={ID} week={week} />
    </AdaptersProvider>,
  );
  return fakes;
}

const rowOf = (name: string) => screen.getByText(name).closest("li") as HTMLElement;

beforeEach(() => sessionStorage.clear());

test("shows the recipe page: hero, meta, ingredients, nutrition, utensils, allergens, steps", async () => {
  renderRecipe("2026-W49");
  expect(await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" })).toBeInTheDocument();
  expect(screen.getByText("with Roasted Broccoli & Jasmine Rice")).toBeInTheDocument();
  expect(screen.getByText("35 min")).toBeInTheDocument();
  // In the meta row and the nutrition table: HelloFork's own figure from the ingredients (ticket #105).
  expect(screen.getAllByText("706 kcal")).toHaveLength(2);
  expect(screen.getByText("Easy")).toBeInTheDocument();
  expect(screen.getByText("Kid Friendly")).toBeInTheDocument();

  // The Plan's 2 people; Pantry items apart.
  expect(screen.getByRole("radio", { name: "2" })).toHaveAttribute("aria-checked", "true");
  const box = within(screen.getByRole("list", { name: "In your box" }));
  expect(box.getByText("Boneless skinless chicken breasts")).toBeInTheDocument();
  expect(within(rowOf("Boneless skinless chicken breasts")).getByText("12 oz")).toBeInTheDocument();
  const pantry = within(screen.getByRole("list", { name: "Not included in your delivery" }));
  expect(pantry.getByText("Salt")).toBeInTheDocument();
  expect(box.queryByText("Salt")).not.toBeInTheDocument();

  expect(within(screen.getByRole("table")).getByText("Protein")).toBeInTheDocument();
  expect(screen.getByText("Baking sheet")).toBeInTheDocument();
  expect(screen.getByText("Soy")).toBeInTheDocument();
  expect(screen.getAllByRole("listitem").filter((li) => li.classList.contains("rx-step"))).toHaveLength(6);
  expect(screen.getAllByRole("link", { name: /Start cooking/ })[0]).toHaveAttribute("href", `#/cook/${ID}?week=2026-W49`);
  // Nothing in it that the person avoids: no notice.
  expect(document.querySelector(".notice")).toBeNull();
});

test("says what the Recipe contains that you avoid, above Start cooking and for any number of people", async () => {
  const contains = "Contains soy and honey, which you avoid.";
  const label = "Gluten-free products can still contain wheat starch. Check the label if you are allergic to wheat.";
  const fakes = createFakeAdapters();
  fakes.store.recipes.set(ID, { ...fakes.store.recipes.get(ID)!, warnings: [contains, label] });
  renderRecipe("2026-W49", fakes);
  const said = await screen.findByText(contains);
  expect(screen.getByText(label)).toBeInTheDocument();
  const start = screen.getAllByRole("link", { name: /Start cooking/ })[0];
  expect(said.compareDocumentPosition(start) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

  fireEvent.click(screen.getByRole("radio", { name: "4" }));
  await waitFor(() => expect(within(rowOf("Boneless skinless chicken breasts")).getByText("1½ lb")).toBeInTheDocument());
  expect(screen.getByText(contains)).toBeInTheDocument();
});

test("steps show their short title above the text, and ingredient rows what they contain", async () => {
  renderRecipe("2026-W49");
  await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" });
  const steps = screen.getAllByRole("listitem").filter((li) => li.classList.contains("rx-step"));
  expect(within(steps[1]).getByRole("heading", { level: 3, name: "Cook the rice" })).toBeInTheDocument();
  // The title comes before the step's text.
  const title = within(steps[1]).getByRole("heading", { level: 3 });
  const text = within(steps[1]).getByText(/In a small pot/);
  expect(title.compareDocumentPosition(text) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

  expect(within(rowOf("Soy sauce")).getByText("Contains soy, wheat")).toBeInTheDocument();
  expect(within(rowOf("Honey")).queryByText(/^Contains/)).not.toBeInTheDocument();
});

test("a Recipe saved before step titles and contains marks still shows, without them", async () => {
  const fakes = createFakeAdapters();
  const r = fakes.store.recipes.get(ID)!;
  fakes.store.recipes.set(ID, {
    ...r,
    ingredients: r.ingredients.map(({ contains: _c, ...i }) => i),
    steps: r.steps.map(({ title: _t, ...s }) => s),
  });
  renderRecipe("2026-W49", fakes);
  await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" });
  expect(screen.queryAllByRole("heading", { level: 3 }).filter((h) => h.classList.contains("rx-step__title"))).toHaveLength(0);
  expect(screen.queryByText(/^Contains/)).not.toBeInTheDocument();
  expect(screen.getAllByRole("listitem").filter((li) => li.classList.contains("rx-step"))).toHaveLength(6);
});

test("the people switch rescales the amounts in US units", async () => {
  renderRecipe();
  await screen.findByText("12 oz");
  fireEvent.click(screen.getByRole("radio", { name: "4" }));
  await waitFor(() => expect(within(rowOf("Boneless skinless chicken breasts")).getByText("1½ lb")).toBeInTheDocument());
  expect(within(rowOf("Honey")).getByText("¼ cup")).toBeInTheDocument();
  expect(within(rowOf("Garlic")).getByText("6 cloves")).toBeInTheDocument();
  expect(within(rowOf("Salt")).getByText("to taste")).toBeInTheDocument();
  expect(screen.getByRole("radio", { name: "4" })).toHaveAttribute("aria-checked", "true");

  fireEvent.click(screen.getByRole("radio", { name: "6" }));
  await waitFor(() => expect(within(rowOf("Boneless skinless chicken breasts")).getByText("2¼ lb")).toBeInTheDocument());
  expect(within(rowOf("Cornstarch")).getByText("1 tbsp")).toBeInTheDocument();
  // The choice carries into cook mode.
  expect(sessionStorage.getItem(`hellofork.people.${ID}`)).toBe("6");
});

test("while the Agent writes the Recipe, the page says so and shows it once it's in", async () => {
  const fakes = createFakeAdapters();
  const recipe = fakes.store.recipes.get(ID)!;
  fakes.store.recipes.delete(ID);
  renderRecipe("2026-W49", fakes);
  const menu = fakes.store.menus.get("2026-W49")!;
  menu.cards = menu.cards.map((c) => (c.id === ID ? { ...c, recipeStatus: "failed" } : c));
  expect(await screen.findByText(/couldn't write this recipe/)).toBeInTheDocument();
  expect(await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" })).toBeInTheDocument();

  fireEvent.click(screen.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect([...fakes.store.jobs.values()].some((j) => j.kind === "recipe" && j.recipeId === ID)).toBe(true));
  // The card says the Agent is on it (the fake's write leaves the card alone, so set it as the core would).
  menu.cards = menu.cards.map((c) => (c.id === ID ? { ...c, recipeStatus: "writing" } : c));
  expect(await screen.findByText(/Your AI is writing this recipe/)).toBeInTheDocument();

  fakes.store.recipes.set(ID, recipe);
  expect(await screen.findByText("Nutrition Values")).toBeInTheDocument();
});

test("mark as cooked is saved", async () => {
  const fakes = createFakeAdapters();
  const menu = fakes.store.menus.get("2026-W49")!;
  menu.cards = menu.cards.map((c) => ({ ...c, cooked: false }));
  renderRecipe("2026-W49", fakes);
  fireEvent.click(await screen.findByRole("button", { name: /Mark as cooked/ }));
  await waitFor(() => expect(screen.getByRole("button", { name: /Cooked/ })).toHaveAttribute("aria-pressed", "true"));
  expect(fakes.store.menus.get("2026-W49")!.cards.find((c) => c.id === ID)!.cooked).toBe(true);
});

test("the hero is the dish's drawn picture and every ingredient row has its icon (ticket #104)", async () => {
  renderRecipe("2026-W49");
  await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" });
  const hero = screen.getByRole("img", { name: "Honey Garlic Chicken" });
  expect(hero.tagName.toLowerCase()).toBe("svg");
  expect(hero.querySelectorAll("image").length).toBeGreaterThan(1);
  const rows = document.querySelectorAll(".rx-ing");
  expect(rows.length).toBeGreaterThan(0);
  for (const row of rows) expect(row.querySelector("img.food-icon")?.getAttribute("src")).toBeTruthy();
  expect(rowOf("Broccoli florets").querySelector("img")?.getAttribute("src")).toMatch(/broccoli\.svg|^data:image\/svg/);
});

test("Nutrition Values say which figures are HelloFork's and which are the Agent's estimate (ticket #105)", async () => {
  // Every ingredient known: no Agent's estimate, and the note says HelloFork worked them out.
  renderRecipe();
  await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" });
  const table = screen.getByRole("table");
  expect(within(table).queryByText("Agent's estimate")).not.toBeInTheDocument();
  expect(screen.getByText(/^Worked out by HelloFork from the ingredients, with USDA data\. Salt/)).toBeInTheDocument();
});

test("a figure the core couldn't work out is labelled as the Agent's estimate", async () => {
  const fakes = createFakeAdapters();
  // Sugar is the Agent's (an ingredient with no USDA sugar value); the rest HelloFork's.
  const get = fakes.recipe.get;
  const scale = fakes.recipe.scale;
  const agentSugar = <T extends Recipe>(r: T): T => ({ ...r, nutritionSources: { ...r.nutritionSources!, sugarG: "agent" } });
  fakes.recipe.get = async (id) => {
    const r = await get(id);
    return r && agentSugar(r);
  };
  fakes.recipe.scale = async (id, people) => agentSugar(await scale(id, people));
  renderRecipe(undefined, fakes);
  await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" });
  const sugar = screen.getByRole("row", { name: /Sugar/ });
  expect(within(sugar).getByText("Agent's estimate")).toBeInTheDocument();
  expect(within(screen.getByRole("row", { name: /Protein/ })).queryByText("Agent's estimate")).not.toBeInTheDocument();
  expect(screen.getByText(/Figures marked “Agent's estimate” are your Agent's/)).toBeInTheDocument();
});

test("HelloFork's sodium says when it counts salt to taste (ticket #125)", async () => {
  // The chicken has "Salt, to taste": the core counts ¼ tsp a serving and says so.
  renderRecipe();
  await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" });
  expect(within(screen.getByRole("row", { name: /Sodium/ })).getByText("Includes ¼ tsp salt (to taste)")).toBeInTheDocument();
  expect(within(screen.getByRole("row", { name: /Protein/ })).queryByText(/salt/)).not.toBeInTheDocument();
  expect(screen.getByText(/sodium counts ¼ teaspoon of salt per serving\.$/)).toBeInTheDocument();
});

test("without salt to taste the sodium has no salt note", async () => {
  const fakes = createFakeAdapters();
  const get = fakes.recipe.get;
  const scale = fakes.recipe.scale;
  const unsalted = <T extends Recipe>(r: T): T => ({ ...r, saltAssumed: undefined });
  fakes.recipe.get = async (id) => {
    const r = await get(id);
    return r && unsalted(r);
  };
  fakes.recipe.scale = async (id, people) => unsalted(await scale(id, people));
  renderRecipe(undefined, fakes);
  await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" });
  expect(within(screen.getByRole("table")).queryByText(/salt/)).not.toBeInTheDocument();
  expect(screen.getByText(/^Worked out by HelloFork from the ingredients, with USDA data\.$/)).toBeInTheDocument();
});

test("a recipe whose figures are all the Agent's says so", async () => {
  // The salmon fixture has ingredients HelloFork's table doesn't know ("Skin-on salmon fillets").
  const fakes = createFakeAdapters();
  render(
    <AdaptersProvider value={fakes}>
      <RecipeScreen id="r_lemon_butter_salmon" />
    </AdaptersProvider>,
  );
  await screen.findByRole("heading", { level: 1, name: "Lemon Butter Salmon" });
  expect(within(screen.getByRole("table")).getAllByText("Agent's estimate")).toHaveLength(9);
  expect(screen.getByText(/^Your Agent's estimate: HelloFork's USDA table doesn't know every ingredient/)).toBeInTheDocument();
});

test("Save on the Recipe page puts it in the Cookbook; an imported Recipe shows as saved (#108)", async () => {
  const fakes = renderRecipe("2026-W49");
  const save = await screen.findByRole("button", { name: "Save" });
  await waitFor(() => expect(save).toBeEnabled());
  fireEvent.click(save);
  expect(await screen.findByRole("button", { name: "Saved" })).toHaveAttribute("aria-pressed", "true");
  expect(fakes.store.cookbook.get(ID)?.source).toBe("saved");
});

test("stars on the Recipe page rate it, and show the Rating it already has (#108)", async () => {
  const fakes = createFakeAdapters();
  fakes.store.ratings.set(ID, 3);
  renderRecipe("2026-W49", fakes);
  const stars = within(await screen.findByRole("radiogroup", { name: "Rate Honey Garlic Chicken" }));
  await waitFor(() => expect(stars.getByRole("radio", { name: "3 stars" })).toHaveAttribute("aria-checked", "true"));
  fireEvent.click(stars.getByRole("radio", { name: "1 star" }));
  await waitFor(() => expect(stars.getByRole("radio", { name: "1 star" })).toHaveAttribute("aria-checked", "true"));
  expect(fakes.store.ratings.get(ID)).toBe(1);
});

// ticket #148: Step pictures.
test("each step shows its Step picture small beside it, and a step without one shows none (ticket #148)", async () => {
  const fakes = createFakeAdapters();
  const r = fakes.store.recipes.get(ID)!;
  // Step 2 keeps the core's picture; step 3 has none (a step the core found no tool or ingredient for).
  // Step 4 names no tool, so it shows its ingredients alone.
  const only = { kind: "ingredients" as const, ingredients: ["honey", "garlic"] };
  fakes.store.recipes.set(ID, {
    ...r,
    steps: r.steps.map((s, i) => (i === 2 ? { ...s, picture: null } : i === 3 ? { ...s, picture: only } : s)),
  });
  renderRecipe("2026-W49", fakes);
  await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" });
  const steps = screen.getAllByRole("listitem").filter((li) => li.classList.contains("rx-step"));

  const tool = r.steps[1].picture;
  expect(tool?.kind).toBe("tool");
  const pic = steps[1].querySelector(".rx-step__picture");
  expect(pic).not.toBeNull();
  expect(pic).toHaveAttribute("aria-hidden", "true");
  expect(pic).toHaveClass("step-picture--tool");
  // The tool is drawn first, then its mark and the step's ingredients: one image each.
  if (tool?.kind !== "tool") throw new Error("step 2 should draw a tool");
  expect(pic!.querySelectorAll("image")).toHaveLength(1 + (tool.mark ? 1 : 0) + tool.ingredients.length);

  expect(steps[2].querySelector(".rx-step__picture")).toBeNull();

  const ings = steps[3].querySelector(".rx-step__picture");
  expect(ings).toHaveClass("step-picture--ingredients");
  expect(ings!.querySelectorAll("image")).toHaveLength(2);

  // The serving step shows the dish's own picture.
  const last = steps[steps.length - 1].querySelector(".rx-step__picture");
  expect(last).toHaveClass("step-picture--dish");
  expect(last!.querySelector("svg.dish-picture")).not.toBeNull();
});
// end ticket #148
