// The Menu against the test-only fake adapters: week tabs, picks up to the Plan's limit, swap, filters, and an
// empty week the Agent fills while the screen polls.
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { advanceJob, fixtures } from "../../adapters/fixtures";
import type { Menu, RecipeCard } from "../../contract";
import { MenuScreen, NO_FILTERS, applyFilters, pickForMe } from "./MenuScreen";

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
    // The core drops the Menu's jobId when it fails and puts the job's reason on the Menu.
    advanceJob(fakes.store, menu.jobId!, { status: "failed", stepLabel: "Your Agent couldn't finish", error: "Claude Code is not signed in." });
    fakes.store.menus.set("2026-W51", { ...menu, status: "failed", jobId: null, error: "Claude Code is not signed in." });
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

/** A coming week's Menu in the fake store. */
function setMenu(fakes: ReturnType<typeof createFakeAdapters>, week: string, patch: Partial<Menu>) {
  const base: Menu = { week, status: "ready", cards: [], picks: [], pickLimit: 3, jobId: null, error: null, suggestedPicks: [], note: null };
  fakes.store.menus.set(week, { ...base, ...patch });
}

function renderWith(week: string, prepare: (fakes: ReturnType<typeof createFakeAdapters>) => void) {
  const fakes = createFakeAdapters();
  prepare(fakes);
  render(
    <AdaptersProvider value={fakes}>
      <MenuScreen week={week} />
    </AdaptersProvider>,
  );
  return fakes;
}

test("a Menu that failed before the first poll shows its reason from the Menu itself (e.g. after a reload)", async () => {
  // No job to read: the reason comes with the Menu (Agent not installed fails the job at once).
  renderWith("2026-W51", (f) => setMenu(f, "2026-W51", { status: "failed", error: "Claude Code is not installed." }));
  expect(await screen.findByRole("heading", { name: "Your Agent couldn't write this Menu" })).toBeInTheDocument();
  expect(screen.getByText("Claude Code is not installed.")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Try again/ })).toBeEnabled();
});

test("a failed Menu that kept some cards still says why", async () => {
  renderWith("2026-W50", (f) => setMenu(f, "2026-W50", { status: "failed", error: "Codex CLI is not signed in.", cards: [{ ...fixtures.menu.cards[0], cooked: false }] }));
  const alert = await screen.findByRole("alert");
  expect(alert).toHaveTextContent("Your Agent couldn't finish this Menu. Codex CLI is not signed in.");
  expect(within(alert).getByRole("button", { name: /Try again/ })).toBeEnabled();
});

test("a coming week with fewer cards than picks offers to write the rest, keeping its cards", async () => {
  const again = { ...fixtures.menu.cards[0], cooked: false, label: "cooked_before" as const };
  const fakes = renderWith("2026-W50", (f) => setMenu(f, "2026-W50", { cards: [again], picks: [again.id] }));
  await screen.findByRole("article", { name: again.title });
  expect(screen.getByText("Only 1 recipe on this Menu so far.")).toBeInTheDocument();
  // Every card is already picked: nothing for "Pick for me" to add.
  expect(screen.queryByRole("button", { name: "Pick for me" })).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: /Write the rest of this Menu/ }));
  expect(await screen.findByRole("status")).toHaveTextContent("Writing your cards");
  const menu = fakes.store.menus.get("2026-W50")!;
  expect(menu.status).toBe("writing");
  expect(menu.cards.map((c) => c.id)).toEqual([again.id]);
  expect(menu.picks).toEqual([again.id]);
  expect(screen.getByRole("article", { name: again.title })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /Write the rest of this Menu/ })).not.toBeInTheDocument();
});

test("a full Menu doesn't offer to write the rest", async () => {
  renderMenu("2026-W49");
  await screen.findByRole("article", { name: "Honey Garlic Chicken" });
  expect(screen.queryByRole("button", { name: /Write the rest of this Menu/ })).not.toBeInTheDocument();
});

test("card labels: one pill each, with an explanation behind a keyboard-reachable info button that Escape closes", async () => {
  renderMenu("2026-W49");
  await screen.findByRole("article", { name: "Honey Garlic Chicken" });
  expect(within(card("Honey Garlic Chicken")).getByText("Light")).toBeInTheDocument();
  expect(within(card("Lemon Butter Salmon")).getByText("From a video")).toBeInTheDocument();
  expect(within(card("Steak Fajita Bowls")).queryByRole("button", { name: /means/ })).not.toBeInTheDocument();

  const info = within(card("Honey Garlic Chicken")).getByRole("button", { name: 'What "Light" means' });
  expect(info.tagName).toBe("BUTTON");
  expect(info).not.toHaveAttribute("tabindex", "-1");
  // Not inside the card's link: a button there would not be reachable on its own.
  expect(info.closest("a")).toBeNull();
  expect(info).toHaveAttribute("aria-expanded", "false");
  fireEvent.click(info);
  expect(info).toHaveAttribute("aria-expanded", "true");
  expect(within(card("Honey Garlic Chicken")).getByRole("note")).toHaveTextContent("650 calories or less per serving.");
  fireEvent.keyDown(info, { key: "Escape" });
  expect(within(card("Honey Garlic Chicken")).queryByRole("note")).not.toBeInTheDocument();
  expect(info).toHaveAttribute("aria-expanded", "false");
  expect(info).toHaveFocus();
});

test("the first card is featured and the headline's full text is in the card link's name", async () => {
  renderMenu("2026-W49");
  await screen.findByRole("article", { name: "Honey Garlic Chicken" });
  const articles = screen.getAllByRole("article");
  expect(articles[0]).toHaveClass("mcard--featured");
  expect(articles.slice(1).filter((a) => a.classList.contains("mcard--featured"))).toHaveLength(0);
  expect(within(card("Honey Garlic Chicken")).getByRole("link", { name: "Honey Garlic Chicken, with Roasted Broccoli & Jasmine Rice" })).toBeInTheDocument();
  expect(within(card("Honey Garlic Chicken")).getByText("with Roasted Broccoli & Jasmine Rice")).toHaveClass("mcard__sub");
  // With filters on, the first card shown is the featured one.
  fireEvent.click(within(screen.getByRole("group", { name: "Filters" })).getByRole("button", { name: "Veggie" }));
  expect(card("Black Bean & Sweet Potato Tacos")).toHaveClass("mcard--featured");
});

test("Pick for me fills the remaining picks in the suggested order, never past the limit, and picks stay editable", async () => {
  const fakes = renderMenu("2026-W49");
  await screen.findByRole("article", { name: "Honey Garlic Chicken" });
  // 3 of 3: nothing to fill.
  expect(screen.queryByRole("button", { name: "Pick for me" })).not.toBeInTheDocument();
  fireEvent.click(within(card("Honey Garlic Chicken")).getByRole("button", { name: "Remove Honey Garlic Chicken" }));
  fireEvent.click(within(card("Lemon Butter Salmon")).getByRole("button", { name: "Remove Lemon Butter Salmon" }));
  await waitFor(() => expect(screen.getByText("1 of 3")).toBeInTheDocument());

  fireEvent.click(screen.getByRole("button", { name: "Pick for me" }));
  await waitFor(() => expect(screen.getByText("3 of 3")).toBeInTheDocument());
  // The Plan's first preference (Meat & Vegetables) first, in display order: chicken, then steak.
  expect(fakes.store.menus.get("2026-W49")?.picks).toEqual(["r_sweet_potato_tacos", "r_honey_garlic_chicken", "r_steak_fajita_bowls"]);
  expect(screen.queryByRole("button", { name: "Pick for me" })).not.toBeInTheDocument();

  const remove = within(card("Steak Fajita Bowls")).getByRole("button", { name: "Remove Steak Fajita Bowls" });
  fireEvent.click(remove);
  await waitFor(() => expect(screen.getByText("2 of 3")).toBeInTheDocument());
});

test("pickForMe keeps the current picks, skips picked and unknown ids, and stops at the limit", () => {
  const menu = { ...fixtures.menu, picks: ["r_lemon_butter_salmon"], suggestedPicks: ["r_gone", "r_lemon_butter_salmon", "r_steak_fajita_bowls", "r_honey_garlic_chicken", "r_sweet_potato_tacos"] };
  expect(pickForMe(menu)).toEqual(["r_lemon_butter_salmon", "r_steak_fajita_bowls", "r_honey_garlic_chicken"]);
  expect(pickForMe({ ...menu, pickLimit: 1 })).toEqual(["r_lemon_butter_salmon"]);
});

test("a short Demo Menu shows the core's note instead of offering to write the rest (#94)", async () => {
  const note = "Only 1 demo recipe fits your Plan's diet and avoid-lists, so this Menu has fewer cards than the 9 a Menu offers.";
  renderWith("2026-W51", (f) => setMenu(f, "2026-W51", { note, cards: [{ ...fixtures.menu.cards[0], cooked: false }] }));
  expect(await screen.findByText(note)).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /Write the rest of this Menu/ })).not.toBeInTheDocument();
});

test("Demo mode's empty Menu says demo recipes are written, not that your Agent writes them (#114)", async () => {
  const fakes = createFakeAdapters();
  fakes.store.settings = { ...fakes.store.settings, agent: "demo" };
  render(
    <AdaptersProvider value={fakes}>
      <MenuScreen week="2026-W51" />
    </AdaptersProvider>,
  );
  // Never the Agent's words first, not even while Settings load.
  await screen.findByRole("heading", { level: 1 });
  expect(screen.queryByText(/Your Agent writes/)).not.toBeInTheDocument();
  expect(await screen.findByText("Demo mode writes about 9 demo recipes that fit your plan. You pick 3.")).toBeInTheDocument();
  expect(screen.queryByText(/Your Agent/)).not.toBeInTheDocument();
});

test("each card shows the core's Price estimate per serving, always called an estimate (#107)", async () => {
  renderMenu("2026-W49");
  await screen.findByRole("article", { name: "Honey Garlic Chicken" });
  // Something in it has no public price (honey, soy sauce): a partial estimate.
  expect(within(card("Honey Garlic Chicken")).getByText("$2.58 per serving · partial estimate")).toBeInTheDocument();
  expect(within(card("Black Bean & Sweet Potato Tacos")).getByText("$2.37 per serving · estimate")).toBeInTheDocument();
  // A card whose Recipe isn't written yet has no figure at all.
  expect(within(card("Steak Fajita Bowls")).queryByText(/per serving/)).not.toBeInTheDocument();
  // Every figure on the screen says it is an estimate.
  for (const price of screen.getAllByText(/\$\d+\.\d\d per serving/)) expect(price.textContent).toMatch(/· (partial )?estimate$/);
  expect(screen.getByText(/Prices are estimates\..*Instacart shows the real total\./)).toBeInTheDocument();
});
