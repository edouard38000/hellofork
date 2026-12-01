// The Cookbook (ticket #108) against the test-only fake adapters: saved and imported Recipes newest first, the
// filters and the search, open and cook links, "Put on a week" (picked, or a full Box's swap), unsaving, and a card
// whose Recipe isn't written yet.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { CookbookScreen, filterEntries } from "./CookbookScreen";

function renderCookbook(setup?: (fakes: ReturnType<typeof createFakeAdapters>) => void | Promise<void>) {
  const fakes = createFakeAdapters();
  const ready = Promise.resolve(setup?.(fakes));
  return ready.then(() => {
    render(
      <AdaptersProvider value={fakes}>
        <CookbookScreen />
      </AdaptersProvider>,
    );
    return fakes;
  });
}

const titles = () => screen.queryAllByRole("article").map((a) => a.getAttribute("aria-label"));

test("lists the imported Recipe and the saved ones, newest first, with their source", async () => {
  await renderCookbook(async (f) => {
    await f.cookbook.save("r_honey_garlic_chicken");
  });
  expect(screen.getByRole("heading", { level: 1, name: "Cookbook" })).toBeInTheDocument();
  await screen.findByRole("article", { name: "Honey Garlic Chicken" });
  expect(titles()).toEqual(["Honey Garlic Chicken", "Lemon Butter Salmon"]);
  expect(within(screen.getByRole("article", { name: "Lemon Butter Salmon" })).getByText("From a video")).toBeInTheDocument();
  expect(within(screen.getByRole("article", { name: "Honey Garlic Chicken" })).getByText("Saved")).toBeInTheDocument();
  const card = within(screen.getByRole("article", { name: "Honey Garlic Chicken" }));
  expect(card.getAllByRole("link")[0]).toHaveAttribute("href", "#/recipe/r_honey_garlic_chicken");
  expect(card.getByRole("link", { name: "Cook Honey Garlic Chicken" })).toHaveAttribute("href", "#/cook/r_honey_garlic_chicken");
});

test("filters by saved, imported and rated, and searches", async () => {
  await renderCookbook(async (f) => {
    await f.cookbook.save("r_honey_garlic_chicken");
    await f.cookbook.save("r_sweet_potato_tacos");
    await f.recipe.rate("r_sweet_potato_tacos", 4);
  });
  await screen.findByRole("article", { name: "Honey Garlic Chicken" });
  expect(titles()).toHaveLength(3);
  fireEvent.click(screen.getByRole("button", { name: "Imported" }));
  expect(titles()).toEqual(["Lemon Butter Salmon"]);
  fireEvent.click(screen.getByRole("button", { name: "Saved" }));
  expect(titles()).toEqual(["Black Bean & Sweet Potato Tacos", "Honey Garlic Chicken"]);
  fireEvent.click(screen.getByRole("button", { name: "Rated" }));
  expect(titles()).toEqual(["Black Bean & Sweet Potato Tacos"]);
  fireEvent.click(screen.getByRole("button", { name: "All" }));
  fireEvent.change(screen.getByRole("searchbox", { name: "Search your Cookbook" }), { target: { value: "salmon" } });
  expect(titles()).toEqual(["Lemon Butter Salmon"]);
  fireEvent.change(screen.getByRole("searchbox", { name: "Search your Cookbook" }), { target: { value: "lasagna" } });
  expect(titles()).toEqual([]);
  expect(screen.getByText("Nothing in your Cookbook matches that.")).toBeInTheDocument();
});

test("rating from the Cookbook shows under the Rated filter, and stays when the card comes back", async () => {
  const fakes = await renderCookbook(async (f) => {
    await f.cookbook.save("r_honey_garlic_chicken");
  });
  const card = within(await screen.findByRole("article", { name: "Lemon Butter Salmon" }));
  fireEvent.click(card.getByRole("radio", { name: "5 stars" }));
  await waitFor(() => expect(fakes.store.ratings.get("r_lemon_butter_salmon")).toBe(5));
  fireEvent.click(screen.getByRole("button", { name: "Rated" }));
  expect(titles()).toEqual(["Lemon Butter Salmon"]);
  fireEvent.click(screen.getByRole("button", { name: "Saved" }));
  expect(titles()).toEqual(["Honey Garlic Chicken"]);
  fireEvent.click(screen.getByRole("button", { name: "All" }));
  const again = within(screen.getByRole("article", { name: "Lemon Butter Salmon" }));
  expect(again.getByRole("radio", { name: "5 stars" })).toHaveAttribute("aria-checked", "true");
});

test("two quick unsaves both stick", async () => {
  const fakes = await renderCookbook(async (f) => {
    await f.cookbook.save("r_honey_garlic_chicken");
  });
  fireEvent.click(await screen.findByRole("button", { name: "Unsave Honey Garlic Chicken" }));
  fireEvent.click(screen.getByRole("button", { name: "Unsave Lemon Butter Salmon" }));
  await waitFor(() => expect(titles()).toEqual([]));
  expect(fakes.store.cookbook.size).toBe(0);
});

test("the stars are one Tab stop, and the arrow keys rate", async () => {
  const fakes = await renderCookbook();
  const stars = within(await screen.findByRole("radiogroup", { name: "Rate Lemon Butter Salmon" }));
  expect(stars.getAllByRole("radio").map((r) => r.tabIndex)).toEqual([0, -1, -1, -1, -1]);
  fireEvent.keyDown(stars.getByRole("radio", { name: "1 star" }), { key: "ArrowRight" });
  await waitFor(() => expect(fakes.store.ratings.get("r_lemon_butter_salmon")).toBe(2));
  await waitFor(() => expect(stars.getAllByRole("radio").map((r) => r.tabIndex)).toEqual([-1, 0, -1, -1, -1]));
});

test("put on a week picks it there and says so", async () => {
  const fakes = await renderCookbook();
  fireEvent.click(await screen.findByRole("button", { name: "Put Lemon Butter Salmon on a week" }));
  const sheet = within(await screen.findByRole("dialog", { name: "Put Lemon Butter Salmon on a week" }));
  // This week and the coming ones only.
  expect(sheet.getAllByRole("button", { name: /^Put on/ }).map((b) => b.getAttribute("aria-label"))).toEqual([
    "Put on This week, Nov 30 – Dec 6",
    "Put on Next week, Dec 7 – 13",
    "Put on In 2 weeks, Dec 14 – 20",
  ]);
  fireEvent.click(sheet.getByRole("button", { name: "Put on In 2 weeks, Dec 14 – 20" }));
  const status = await screen.findByRole("status");
  expect(status).toHaveTextContent("Lemon Butter Salmon is in your Box for Dec 14 – 20.");
  expect(within(status).getByRole("link", { name: "See that Menu" })).toHaveAttribute("href", "#/menu?week=2026-W51");
  expect(fakes.store.menus.get("2026-W51")?.picks).toEqual(["r_lemon_butter_salmon"]);
});

test("a full Box offers a swap within the Plan's recipes per week", async () => {
  const fakes = await renderCookbook(async (f) => {
    // This week's Box holds the Plan's 3, without the salmon.
    const menu = f.store.menus.get("2026-W49")!;
    f.store.menus.set("2026-W49", { ...menu, picks: ["r_honey_garlic_chicken", "r_sweet_potato_tacos", "r_steak_fajita_bowls"] });
  });
  fireEvent.click(await screen.findByRole("button", { name: "Put Lemon Butter Salmon on a week" }));
  const sheet = within(await screen.findByRole("dialog"));
  fireEvent.click(sheet.getByRole("button", { name: "Put on This week, Nov 30 – Dec 6" }));
  expect(await sheet.findByRole("heading", { name: "Your Box is full" })).toBeInTheDocument();
  expect(fakes.store.menus.get("2026-W49")?.picks).not.toContain("r_lemon_butter_salmon");
  fireEvent.click(sheet.getByRole("button", { name: "Swap out Black Bean & Sweet Potato Tacos" }));
  expect(await screen.findByRole("status")).toHaveTextContent("Lemon Butter Salmon is in your Box for Nov 30 – Dec 6.");
  expect(fakes.store.menus.get("2026-W49")?.picks).toEqual(["r_honey_garlic_chicken", "r_steak_fajita_bowls", "r_lemon_butter_salmon"]);
});

test("unsave takes it out of the Cookbook and keeps its Rating", async () => {
  const fakes = await renderCookbook(async (f) => {
    await f.recipe.rate("r_lemon_butter_salmon", 2);
  });
  fireEvent.click(await screen.findByRole("button", { name: "Unsave Lemon Butter Salmon" }));
  await waitFor(() => expect(titles()).toEqual([]));
  expect(fakes.store.cookbook.has("r_lemon_butter_salmon")).toBe(false);
  expect(fakes.store.ratings.get("r_lemon_butter_salmon")).toBe(2);
  expect(screen.getByRole("heading", { name: "Your Cookbook is empty" })).toBeInTheDocument();
});

test("a saved card whose Recipe isn't written can be opened but not cooked or put on a week", async () => {
  await renderCookbook(async (f) => {
    await f.cookbook.save("r_steak_fajita_bowls");
  });
  const card = within(await screen.findByRole("article", { name: "Steak Fajita Bowls" }));
  expect(card.getByText(/isn't written yet/)).toBeInTheDocument();
  expect(card.getByRole("button", { name: "Put Steak Fajita Bowls on a week" })).toBeDisabled();
  expect(card.getByText("Cook").closest("a")).toHaveAttribute("aria-disabled", "true");
  expect(card.getAllByRole("link")[0]).toHaveAttribute("href", "#/recipe/r_steak_fajita_bowls");
});

test("filterEntries keeps every word of the search", () => {
  const entry = (title: string, source: "saved" | "imported", rating: 1 | 5 | null) =>
    ({ card: { title, subtitle: "with Rice", mainProtein: "chicken" }, source, savedAt: "", rating }) as never;
  const all = [entry("Honey Garlic Chicken", "saved", null), entry("Chicken Tikka", "imported", 5)];
  expect(filterEntries(all, "all", "garlic chicken")).toHaveLength(1);
  expect(filterEntries(all, "all", "  RICE ")).toHaveLength(2);
  expect(filterEntries(all, "rated", "")).toHaveLength(1);
});
