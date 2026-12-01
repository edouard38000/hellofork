// The Recipe page's Similar recipes row (ticket #110) against the test-only fake adapters: the row shows the core's
// cards with their dish pictures, hides when nothing is similar, and puts a recipe on a week's Menu. The ranking
// itself is the core's (crates/hellofork-core/tests/it/similar.rs).
import { configure, fireEvent, getConfig, render, screen, waitFor, within } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import type { RecipeId } from "../../contract";
import { RecipeScreen } from "./RecipeScreen";

function renderRecipe(id: RecipeId, fakes = createFakeAdapters()) {
  render(
    <AdaptersProvider value={fakes}>
      <RecipeScreen id={id} week="2026-W49" />
    </AdaptersProvider>,
  );
  return fakes;
}

// Every test here renders the whole Recipe page, and role queries over it are slow in jsdom. Under a loaded full run
// (many workers at once) a first render went past Testing Library's 1 s default, and the row's find timed out (#135),
// so the waits here get 5 s and each test 15 s, put back after the file even if test files ever share a worker.
const asyncUtilTimeout = getConfig().asyncUtilTimeout;
configure({ asyncUtilTimeout: 5000 });
vi.setConfig({ testTimeout: 15000 });
afterAll(() => {
  configure({ asyncUtilTimeout });
  vi.resetConfig();
});

beforeEach(() => sessionStorage.clear());

test("the row shows similar recipes the person already has, each opening its own page", async () => {
  renderRecipe("r_honey_garlic_chicken");
  // The page first, then its row: the file's first test also pays the cold first render.
  await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" });
  const row = within(await screen.findByRole("list", { name: "Similar recipes" }));
  expect(screen.getByRole("heading", { level: 2, name: "Similar recipes" })).toBeInTheDocument();
  const card = within(row.getByRole("listitem", { name: "Lemon Butter Salmon" }));
  expect(card.getByRole("link", { name: /Lemon Butter Salmon/ })).toHaveAttribute("href", "#/recipe/r_lemon_butter_salmon");
  expect(card.getByRole("img", { name: "Lemon Butter Salmon" })).toBeInTheDocument();
  expect(card.getByText("30 min · 690 cal")).toBeInTheDocument();
  // Never the page's own Recipe.
  expect(row.queryByRole("listitem", { name: "Honey Garlic Chicken" })).not.toBeInTheDocument();
});

test("the row hides when nothing is similar", async () => {
  const fakes = createFakeAdapters();
  const asked = vi.spyOn(fakes.recipe, "similar");
  renderRecipe("r_sweet_potato_tacos", fakes);
  await screen.findByRole("heading", { level: 1, name: "Black Bean & Sweet Potato Tacos" });
  await waitFor(() => expect(asked).toHaveBeenCalledWith("r_sweet_potato_tacos"));
  await expect(asked.mock.results[0].value).resolves.toEqual([]);
  expect(screen.queryByRole("heading", { name: "Similar recipes" })).not.toBeInTheDocument();
  expect(screen.queryByRole("list", { name: "Similar recipes" })).not.toBeInTheDocument();
});

test("a dish rated 1 or 2 stays out, and the row hides when it was the only one", async () => {
  const fakes = createFakeAdapters();
  await fakes.recipe.rate("r_lemon_butter_salmon", 2);
  const asked = vi.spyOn(fakes.recipe, "similar");
  renderRecipe("r_honey_garlic_chicken", fakes);
  await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" });
  await waitFor(() => expect(asked).toHaveBeenCalled());
  await expect(asked.mock.results[0].value).resolves.toEqual([]);
  expect(screen.queryByRole("list", { name: "Similar recipes" })).not.toBeInTheDocument();
});

test("put on a week picks it there and says so", async () => {
  const fakes = renderRecipe("r_honey_garlic_chicken");
  fireEvent.click(await screen.findByRole("button", { name: "Put Lemon Butter Salmon on a week" }));
  const sheet = within(await screen.findByRole("dialog", { name: "Put Lemon Butter Salmon on a week" }));
  // This week and the coming ones only.
  expect((await sheet.findAllByRole("button", { name: /^Put on/ })).map((b) => b.getAttribute("aria-label"))).toEqual([
    "Put on This week, Nov 30 – Dec 6",
    "Put on Next week, Dec 7 – 13",
    "Put on In 2 weeks, Dec 14 – 20",
  ]);
  fireEvent.click(sheet.getByRole("button", { name: "Put on Next week, Dec 7 – 13" }));
  const status = await screen.findByText(/is in your Box for/);
  expect(status.closest("[role=status]")).toHaveTextContent("Lemon Butter Salmon is in your Box for Dec 7 – 13.");
  expect(within(status.closest("[role=status]") as HTMLElement).getByRole("link", { name: "See that Menu" })).toHaveAttribute("href", "#/menu?week=2026-W50");
  expect(fakes.store.menus.get("2026-W50")?.picks).toEqual(["r_lemon_butter_salmon"]);
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
});

test("a full Box offers a swap", async () => {
  const fakes = createFakeAdapters();
  const menu = fakes.store.menus.get("2026-W49")!;
  fakes.store.menus.set("2026-W49", { ...menu, picks: ["r_honey_garlic_chicken", "r_sweet_potato_tacos", "r_steak_fajita_bowls"] });
  renderRecipe("r_honey_garlic_chicken", fakes);
  fireEvent.click(await screen.findByRole("button", { name: "Put Lemon Butter Salmon on a week" }));
  const sheet = within(await screen.findByRole("dialog"));
  fireEvent.click(await sheet.findByRole("button", { name: "Put on This week, Nov 30 – Dec 6" }));
  expect(await sheet.findByRole("heading", { name: "Your Box is full" })).toBeInTheDocument();
  fireEvent.click(sheet.getByRole("button", { name: "Swap out Black Bean & Sweet Potato Tacos" }));
  expect(await screen.findByText(/is in your Box for/)).toBeInTheDocument();
  expect(fakes.store.menus.get("2026-W49")?.picks).toEqual(["r_honey_garlic_chicken", "r_steak_fajita_bowls", "r_lemon_butter_salmon"]);
});
