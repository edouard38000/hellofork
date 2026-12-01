// Share and print (ticket #109) on the Recipe page, the Box and the Cookbook, against the test-only fakes: Copy puts
// the core's Recipe text (the shared cases in src/data/fixtures/recipe-text-cases.json) on the clipboard at the
// servings shown, Share hands the same text to the share adapter, and Print draws the two-page card and calls
// window.print.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { RECIPE_TEXT_CASES } from "../../adapters/recipe/fakeText";
import { BoxScreen } from "../../screens/Box/BoxScreen";
import { CookbookScreen } from "../../screens/Cookbook/CookbookScreen";
import { RecipeScreen } from "../../screens/Recipe/RecipeScreen";

const ID = "r_honey_garlic_chicken";
const textAt = (people: number) => RECIPE_TEXT_CASES.find((c) => c.recipeId === ID && c.people === people)!.text;

function renderWith(ui: React.ReactNode, fakes = createFakeAdapters()) {
  render(<AdaptersProvider value={fakes}>{ui}</AdaptersProvider>);
  return fakes;
}

let print: ReturnType<typeof vi.fn>;
beforeEach(() => {
  sessionStorage.clear();
  print = vi.fn();
  window.print = print as unknown as typeof window.print;
});
afterEach(() => {
  document.body.classList.remove("printing-card");
});

test("Recipe page: Copy recipe puts the core's Recipe text at the chosen servings on the clipboard", async () => {
  const fakes = renderWith(<RecipeScreen id={ID} week="2026-W49" />);
  await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" });
  fireEvent.click(screen.getByRole("button", { name: /Copy recipe/ }));
  await waitFor(() => expect(fakes.store.clipboard).toEqual([textAt(2)]));
  expect(await screen.findByText("Recipe copied")).toBeInTheDocument();

  // The servings switch carries into the text.
  fireEvent.click(screen.getByRole("radio", { name: "4" }));
  await waitFor(() => expect(screen.getByRole("radio", { name: "4" })).toHaveAttribute("aria-checked", "true"));
  fireEvent.click(screen.getByRole("button", { name: /Copy recipe/ }));
  await waitFor(() => expect(fakes.store.clipboard).toEqual([textAt(2), textAt(4)]));
  expect(textAt(4)).toContain("Serves 4");
});

test("Recipe page: Share… hands the same text to the share adapter", async () => {
  const fakes = renderWith(<RecipeScreen id={ID} week="2026-W49" />);
  await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" });
  const spy = vi.spyOn(fakes.share, "share");
  fireEvent.click(screen.getByRole("button", { name: /Share…/ }));
  await waitFor(() => expect(spy).toHaveBeenCalledWith(textAt(2)));
  expect(fakes.store.shared).toEqual([textAt(2)]);
});

test("Share… is hidden where the device has no share sheet", async () => {
  const fakes = createFakeAdapters();
  fakes.share.canShare = () => false;
  renderWith(<RecipeScreen id={ID} week="2026-W49" />, fakes);
  await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" });
  expect(screen.getByRole("button", { name: /Copy recipe/ })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /Share…/ })).not.toBeInTheDocument();
});

test("a failed copy says why", async () => {
  const fakes = createFakeAdapters();
  fakes.share.copy = () => Promise.reject(new Error("The clipboard is busy."));
  renderWith(<RecipeScreen id={ID} week="2026-W49" />, fakes);
  await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" });
  fireEvent.click(screen.getByRole("button", { name: /Copy recipe/ }));
  expect(await screen.findByText("The clipboard is busy.")).toBeInTheDocument();
});

test("Recipe page: Print recipe card draws the two-page card and calls window.print", async () => {
  renderWith(<RecipeScreen id={ID} week="2026-W49" />);
  await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" });
  fireEvent.click(screen.getByRole("button", { name: /Print recipe card/ }));
  await waitFor(() => expect(print).toHaveBeenCalledTimes(1));

  const card = document.querySelector(".print-root .pc") as HTMLElement;
  expect(card).not.toBeNull();
  expect(document.body).toHaveClass("printing-card");
  const [front, steps] = Array.from(card.querySelectorAll(".pc-page"));
  // Page 1: the SVG dish picture (never a photo), ingredients at the servings with icons, allergens, nutrition.
  expect(front.querySelector("svg.dish-picture")).not.toBeNull();
  expect(within(front as HTMLElement).getByText("Serves 2 · 35 min total · Easy")).toBeInTheDocument();
  const ing = within(within(front as HTMLElement).getByRole("list", { name: "Ingredients" }));
  expect(ing.getByText("12 oz")).toBeInTheDocument();
  expect(ing.getByText("Boneless skinless chicken breasts")).toBeInTheDocument();
  expect(front.querySelectorAll(".pc-ing__icon").length).toBeGreaterThan(0);
  expect(within(front as HTMLElement).getByText("Soy, Wheat")).toBeInTheDocument();
  expect(within(front as HTMLElement).getByText("Protein")).toBeInTheDocument();
  // Page 2: the numbered steps with their titles.
  expect(steps).toHaveClass("pc-page--steps");
  expect(within(steps as HTMLElement).getAllByRole("listitem")).toHaveLength(6);
  expect(within(steps as HTMLElement).getByRole("heading", { level: 3, name: "Cook the rice" })).toBeInTheDocument();
  expect(card.querySelector("img[src*='.jpg'], img[src*='.png']")).toBeNull();

  // The dialog closing takes the card away. The portal leaves at commit, but the class goes in the print effect's
  // cleanup, which React may run a task later (passive effects): wait for both, not one then the other (#133).
  window.dispatchEvent(new Event("afterprint"));
  await waitFor(() => {
    expect(document.querySelector(".print-root")).toBeNull();
    expect(document.body).not.toHaveClass("printing-card");
  });
});

test("Box: each recipe can be copied, shared and printed at the Box's servings", async () => {
  const fakes = renderWith(<BoxScreen week="2026-W49" />);
  const recipes = within(await screen.findByRole("region", { name: /Your recipes/ }));
  expect(await recipes.findByRole("link", { name: "Honey Garlic Chicken" })).toBeInTheDocument();
  fireEvent.click(recipes.getByRole("button", { name: "Copy recipe: Honey Garlic Chicken" }));
  await waitFor(() => expect(fakes.store.clipboard).toEqual([textAt(2)]));
  fireEvent.click(recipes.getByRole("button", { name: "Share Honey Garlic Chicken" }));
  await waitFor(() => expect(fakes.store.shared).toEqual([textAt(2)]));
  fireEvent.click(recipes.getByRole("button", { name: "Print recipe card: Honey Garlic Chicken" }));
  await waitFor(() => expect(print).toHaveBeenCalledTimes(1));
  expect(document.querySelectorAll(".print-root")).toHaveLength(1);
  expect(within(document.querySelector(".print-root") as HTMLElement).getByRole("heading", { level: 1, name: "Honey Garlic Chicken" })).toBeInTheDocument();

  // Printing another recipe swaps the card: one card on the page at a time.
  fireEvent.click(recipes.getByRole("button", { name: /Print recipe card: Lemon Butter Salmon/ }));
  await waitFor(() => expect(print).toHaveBeenCalledTimes(2));
  expect(document.querySelectorAll(".print-root")).toHaveLength(1);
  expect(within(document.querySelector(".print-root") as HTMLElement).getByRole("heading", { level: 1, name: "Lemon Butter Salmon" })).toBeInTheDocument();
  window.dispatchEvent(new Event("afterprint"));
  await waitFor(() => expect(document.querySelector(".print-root")).toBeNull());
});

test("Cookbook: a written Recipe's card can be copied, shared and printed", async () => {
  const fakes = createFakeAdapters();
  await fakes.cookbook.save(ID);
  renderWith(<CookbookScreen />, fakes);
  const card = within(await screen.findByRole("article", { name: "Honey Garlic Chicken" }));
  fireEvent.click(card.getByRole("button", { name: "Copy recipe: Honey Garlic Chicken" }));
  // No servings on the Cookbook: the Plan's (2 people in the fixtures).
  await waitFor(() => expect(fakes.store.clipboard).toEqual([textAt(2)]));
  fireEvent.click(card.getByRole("button", { name: "Share Honey Garlic Chicken" }));
  await waitFor(() => expect(fakes.store.shared).toEqual([textAt(2)]));
  fireEvent.click(card.getByRole("button", { name: "Print recipe card: Honey Garlic Chicken" }));
  await waitFor(() => expect(print).toHaveBeenCalledTimes(1));
  window.dispatchEvent(new Event("afterprint"));
  await waitFor(() => expect(document.querySelector(".print-root")).toBeNull());
});

// ticket #150: Step pictures on the printable card's steps page.
test("Print recipe card: the steps page shows each step's Step picture, and none for a step without one (#150)", async () => {
  const fakes = createFakeAdapters();
  const r = fakes.store.recipes.get(ID)!;
  fakes.store.recipes.set(ID, { ...r, steps: r.steps.map((s, i) => (i === 2 ? { ...s, picture: null } : s)) });
  renderWith(<RecipeScreen id={ID} week="2026-W49" />, fakes);
  await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" });
  fireEvent.click(screen.getByRole("button", { name: /Print recipe card/ }));
  await waitFor(() => expect(print).toHaveBeenCalledTimes(1));

  const steps = document.querySelector(".print-root .pc-page--steps") as HTMLElement;
  const items = within(steps).getAllByRole("listitem");
  expect(items).toHaveLength(6);
  items.forEach((li, i) => {
    const pic = li.querySelector(".pc-step__picture");
    if (i === 2) return expect(pic).toBeNull();
    expect(pic).not.toBeNull();
    expect(pic).toHaveAttribute("aria-hidden", "true");
  });
  expect(items[0].querySelector(".pc-step__picture")).toHaveClass("step-picture--tool");
  expect(items[5].querySelector(".pc-step__picture svg.dish-picture")).not.toBeNull();
  // Drawn from the bundled SVG icons, never a photo.
  expect(steps.querySelector("img[src*='.jpg'], img[src*='.png'], image[href*='.jpg'], image[href*='.png']")).toBeNull();
  window.dispatchEvent(new Event("afterprint"));
  await waitFor(() => expect(document.querySelector(".print-root")).toBeNull());
});
// end ticket #150
