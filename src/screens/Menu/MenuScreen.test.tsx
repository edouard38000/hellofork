// The Menu against the test-only fake adapters: week tabs, picks up to the Plan's limit, swap, filters, and an
// empty week the Agent fills while the screen polls.
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { advanceJob, fixtures } from "../../adapters/fixtures";
import type { RecipeCard } from "../../contract";
import { MenuScreen, NO_FILTERS, applyFilters } from "./MenuScreen";

function renderMenu(week?: string) {
  const fakes = createFakeAdapters();
  render(
    <AdaptersProvider value={fakes}>
      <MenuScreen week={week} />
    </AdaptersProvider>,
  );
  return fakes;
}

const card = (title: string) => screen.getByRole("article", { name: title });

test("shows this week's Menu with week tabs, cards and the picks counter", async () => {
  renderMenu();
  expect(await screen.findByRole("heading", { level: 1, name: "Menu for Nov 30 – Dec 6" })).toBeInTheDocument();
  const tabs = within(screen.getByRole("navigation", { name: "Weeks" }));
  expect(tabs.getAllByRole("link")).toHaveLength(3);
  expect(tabs.getByRole("link", { name: /This week/ })).toHaveAttribute("aria-current", "page");
  expect(tabs.getByRole("link", { name: /Next week.*Dec 7 – 13/ })).toHaveAttribute("href", "#/menu?week=2026-W50");
  expect(await screen.findByRole("article", { name: "Honey Garlic Chicken" })).toBeInTheDocument();
  expect(screen.getAllByRole("article")).toHaveLength(4);
  expect(within(card("Honey Garlic Chicken")).getByText("with Roasted Broccoli & Jasmine Rice")).toBeInTheDocument();
  expect(within(card("Honey Garlic Chicken")).getByRole("link")).toHaveAttribute("href", "#/recipe/r_honey_garlic_chicken?week=2026-W49");
  expect(screen.getByText("3 of 3")).toBeInTheDocument();
  expect(screen.getByRole("link", { name: "See your box" })).toHaveAttribute("href", "#/box?week=2026-W49");
});

test("picks stop at the Plan's limit and persist", async () => {
  const fakes = renderMenu("2026-W49");
  await screen.findByRole("article", { name: "Steak Fajita Bowls" });
  // 3 of 3 picked: the fourth card can't be added.
  expect(within(card("Steak Fajita Bowls")).getByRole("button", { name: "Add Steak Fajita Bowls" })).toBeDisabled();

  fireEvent.click(within(card("Lemon Butter Salmon")).getByRole("button", { name: "Remove Lemon Butter Salmon" }));
  await waitFor(() => expect(screen.getByText("2 of 3")).toBeInTheDocument());
  expect(screen.getByRole("link", { name: "Pick 1 more" })).toBeInTheDocument();
  const add = within(card("Steak Fajita Bowls")).getByRole("button", { name: "Add Steak Fajita Bowls" });
  expect(add).toBeEnabled();
  fireEvent.click(add);
  await waitFor(() => expect(screen.getByText("3 of 3")).toBeInTheDocument());
  expect(fakes.store.menus.get("2026-W49")?.picks).toEqual(["r_honey_garlic_chicken", "r_sweet_potato_tacos", "r_steak_fajita_bowls"]);
});

test("swap replaces one card in place and keeps its pick", async () => {
  const fakes = renderMenu("2026-W49");
  await screen.findByRole("article", { name: "Honey Garlic Chicken" });
  fireEvent.click(screen.getByRole("button", { name: "Swap Honey Garlic Chicken" }));
  expect(await screen.findByRole("article", { name: "Swapped Honey Garlic Chicken" })).toBeInTheDocument();
  expect(screen.queryByRole("article", { name: "Honey Garlic Chicken" })).not.toBeInTheDocument();
  const titles = screen.getAllByRole("article").map((a) => a.getAttribute("aria-label"));
  expect(titles).toEqual(["Swapped Honey Garlic Chicken", "Black Bean & Sweet Potato Tacos", "Lemon Butter Salmon", "Steak Fajita Bowls"]);
  expect(within(card("Swapped Honey Garlic Chicken")).getByRole("button", { name: /Remove/ })).toHaveAttribute("aria-pressed", "true");
  expect(fakes.store.menus.get("2026-W49")?.picks[0]).toBe("r_swap_1");
});

test("filters narrow the grid", async () => {
  renderMenu("2026-W49");
  await screen.findByRole("article", { name: "Honey Garlic Chicken" });
  const filters = within(screen.getByRole("group", { name: "Filters" }));
  fireEvent.click(filters.getByRole("button", { name: "Veggie" }));
  expect(screen.getAllByRole("article").map((a) => a.getAttribute("aria-label"))).toEqual(["Black Bean & Sweet Potato Tacos"]);
  fireEvent.click(filters.getByRole("button", { name: "Pescatarian" }));
  expect(screen.getAllByRole("article")).toHaveLength(2);
  fireEvent.click(filters.getByRole("button", { name: "Under 650 cal" }));
  expect(screen.getByText("No recipes match these filters.")).toBeInTheDocument();
  fireEvent.click(filters.getByRole("button", { name: "Under 650 cal" }));
  fireEvent.click(filters.getByRole("button", { name: "Veggie" }));
  fireEvent.click(filters.getByRole("button", { name: "Pescatarian" }));
  fireEvent.click(filters.getByRole("button", { name: /30 min or less/ }));
  expect(screen.getAllByRole("article").map((a) => a.getAttribute("aria-label"))).toEqual(["Lemon Butter Salmon", "Steak Fajita Bowls"]);
});

test("an empty week: the Agent writes it and cards show up while the screen polls", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  try {
    const fakes = renderMenu("2026-W51");
    const go = await screen.findByRole("button", { name: /Write my Menu/ });
    expect(screen.getByText(/writes about 9 recipes that fit your plan/)).toBeInTheDocument();
    fireEvent.click(go);
    expect(await screen.findByRole("status")).toHaveTextContent("Writing your cards");

    // The core stores the cards as they arrive.
    const menu = fakes.store.menus.get("2026-W51")!;
    const arrived: RecipeCard[] = fixtures.menu.cards.slice(0, 2).map((c) => ({ ...c, cooked: false }));
    fakes.store.menus.set("2026-W51", { ...menu, cards: arrived });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1100);
    });
    expect(screen.getAllByRole("article")).toHaveLength(2);

    fakes.store.menus.set("2026-W51", { ...menu, status: "ready", jobId: null, cards: fixtures.menu.cards });
    advanceJob(fakes.store, menu.jobId!);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1100);
    });
    await waitFor(() => expect(screen.getAllByRole("article")).toHaveLength(4));
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    expect(screen.getByText("0 of 3")).toBeInTheDocument();
  } finally {
    vi.useRealTimers();
  }
});

test("a failed Menu shows the Agent's reason and offers to try again", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  try {
    const fakes = renderMenu("2026-W51");
    fireEvent.click(await screen.findByRole("button", { name: /Write my Menu/ }));
    expect(await screen.findByRole("status")).toBeInTheDocument();
    const menu = fakes.store.menus.get("2026-W51")!;
    // The core drops the Menu's jobId when it fails; the job keeps the reason.
    advanceJob(fakes.store, menu.jobId!, { status: "failed", stepLabel: "Your Agent couldn't finish", error: "Claude Code is not signed in." });
    fakes.store.menus.set("2026-W51", { ...menu, status: "failed", jobId: null });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1100);
    });
    expect(await screen.findByText("Claude Code is not signed in.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Try again/ })).toBeEnabled();
  } finally {
    vi.useRealTimers();
  }
});

test("without a Plan the empty Menu sends you to the Plan picker", async () => {
  const fakes = createFakeAdapters();
  fakes.store.plan = null;
  render(
    <AdaptersProvider value={fakes}>
      <MenuScreen week="2026-W51" />
    </AdaptersProvider>,
  );
  expect(await screen.findByRole("link", { name: "Choose your plan" })).toHaveAttribute("href", "#/plan");
});

test("applyFilters with no filters keeps every card", () => {
  expect(applyFilters(fixtures.menu.cards, NO_FILTERS)).toHaveLength(4);
});
