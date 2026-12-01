// The Recipe page against the test-only fake adapters (shared fixtures): the page's sections, step titles and
// "contains" marks (ticket #59), the people switch rescaling amounts, the "being written" state and the cooked mark.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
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
  // In the meta row and the nutrition table.
  expect(screen.getAllByText("640 kcal")).toHaveLength(2);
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
  expect(await screen.findByText(/Your AI is writing this recipe/, undefined, { timeout: 4000 })).toBeInTheDocument();

  fakes.store.recipes.set(ID, recipe);
  expect(await screen.findByText("Nutrition Values", undefined, { timeout: 4000 })).toBeInTheDocument();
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
