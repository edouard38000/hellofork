// The Plan picker against the test-only fake adapters: the saved Plan comes back, preferences stop at 6, and
// saving sends the whole Plan and goes to the Menu.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { PlanPicker, splitAvoid } from "./PlanPicker";

function renderPicker(noPlan = false) {
  const fakes = createFakeAdapters();
  if (noPlan) fakes.store.plan = null;
  render(
    <AdaptersProvider value={fakes}>
      <PlanPicker />
    </AdaptersProvider>,
  );
  return fakes;
}

afterEach(() => {
  location.hash = "";
});

test("shows the saved Plan and saves changes, then goes to the Menu", async () => {
  const fakes = renderPicker();
  expect(await screen.findByRole("heading", { level: 1, name: "Your plan" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Meat & Veggies/ })).toHaveAttribute("aria-pressed", "true");
  expect(screen.getByRole("button", { name: /Quick & Easy/ })).toHaveAttribute("aria-pressed", "true");
  expect(screen.getByRole("radio", { name: "2", checked: true })).toBeInTheDocument();
  expect(screen.getByLabelText("Ingredients you don't eat")).toHaveValue("mushrooms");
  const summary = within(screen.getByRole("complementary", { name: "Plan summary" }));
  expect(summary.getByText("3 meals for 2 people per week")).toBeInTheDocument();

  fireEvent.click(within(screen.getByRole("radiogroup", { name: "Number of people" })).getByRole("radio", { name: "4" }));
  fireEvent.click(within(screen.getByRole("radiogroup", { name: "Recipes per week" })).getByRole("radio", { name: "5" }));
  fireEvent.click(screen.getByRole("button", { name: /^Veggie/ }));
  fireEvent.click(screen.getByRole("button", { name: "Sesame" }));
  fireEvent.change(screen.getByLabelText("Ingredients you don't eat"), { target: { value: "mushrooms, cilantro" } });
  expect(summary.getByText("5 meals for 4 people per week")).toBeInTheDocument();
  expect(summary.getByText("20")).toBeInTheDocument();
  expect(summary.getByText("Peanuts, Sesame, mushrooms, cilantro")).toBeInTheDocument();

  fireEvent.click(screen.getByRole("button", { name: "Save plan" }));
  await waitFor(() => expect(location.hash).toBe("#/menu"));
  expect(fakes.store.plan).toEqual({
    preferences: ["meat_and_veggies", "quick_and_easy", "veggie"],
    people: 4,
    recipesPerWeek: 5,
    avoidAllergens: ["peanuts", "sesame"],
    avoidIngredients: ["mushrooms", "cilantro"],
    notes: "We like it a little spicy.",
    // Diet and tastes are ticket 22's screen; saving keeps the saved Plan's.
    diet: "flexitarian",
    tastes: {
      likes: [
        { kind: "cuisine", option: "mexican" },
        { kind: "dish_type", option: "bowls" },
      ],
      dislikes: [{ kind: "protein", option: "lamb" }],
    },
  });
});

test("a first Plan starts from defaults, needs a preference, and stops at 6", async () => {
  renderPicker(true);
  expect(await screen.findByRole("heading", { level: 1, name: "Personalize your plan" })).toBeInTheDocument();
  const select = screen.getByRole("button", { name: "Select this plan" });
  fireEvent.click(screen.getByRole("button", { name: /Meat & Veggies/ }));
  expect(select).toBeDisabled();
  const labels = [/^Veggie/, /Family Friendly/, /Fit & Wholesome/, /Quick & Easy/, /Pescatarian/, /Calorie Smart/];
  for (const l of labels) fireEvent.click(screen.getByRole("button", { name: l }));
  expect(screen.getByRole("button", { name: /Calorie Smart/ })).toHaveAttribute("aria-pressed", "true");
  // Six picked: the rest can't be added.
  expect(screen.getByRole("button", { name: /High Protein/ })).toHaveAttribute("aria-pressed", "false");
  expect(screen.getByRole("button", { name: /High Protein/ })).toBeDisabled();
  expect(select).toBeEnabled();
});

test("splits the avoid list on commas and lines", () => {
  expect(splitAvoid(" cilantro, pork ,\nno mushrooms,, ")).toEqual(["cilantro", "pork", "no mushrooms"]);
});
