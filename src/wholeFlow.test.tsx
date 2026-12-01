// The whole flow on the screens (ticket #86): the App against ONE set of the test-only fake adapters, starting from a
// clean state (no Agent, no Store, no Plan, no Menu, no Order), walked in order as a person would: onboarding, Plan,
// Menu, Recipe, Cook mode, Box, Order (Store list), Past weeks. Each step asserts the screen's main heading and one key
// element, so a break anywhere in the chain fails on that screen's step. The Rust side of the same walk is
// crates/hellofork-core/tests/whole_flow.rs.
//
// Spec 2's walk (ticket #113) is the second test: goals step → badges → save to the Cookbook → Cook → rate → Order →
// "Did you place this order?" Yes → Past weeks shows the week Ordered. It runs with an Agent that fills the Instacart
// cart, since "Did you place this order?" only comes after an Order's checkout link opened; a Store list has no
// checkout link, so the first walk can't reach it (its Order keeps "Mark as ordered").
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { App } from "./App";
import { AdaptersProvider } from "./adapters";
import { createFakeAdapters } from "./adapters/fake";
import { advanceJob, fixtures } from "./adapters/fixtures";

const THIS_WEEK = fixtures.menu.week;

/** A person following a link: it must be on the screen, and its href becomes the URL. */
function follow(link: HTMLElement) {
  const target = link.getAttribute("href");
  expect(target).toMatch(/^#\//);
  act(() => {
    location.hash = target!;
  });
}

const h1 = (name: string | RegExp) => screen.findByRole("heading", { level: 1, name });
const press = (name: string | RegExp) => fireEvent.click(screen.getByRole("button", { name }));

beforeEach(() => {
  // jsdom has no scrolling; the router scrolls to the top on each new screen.
  vi.spyOn(window, "scrollTo").mockImplementation(() => undefined);
  sessionStorage.clear();
  localStorage.clear();
  location.hash = "";
});
afterEach(() => {
  vi.restoreAllMocks();
  location.hash = "";
  sessionStorage.clear();
  localStorage.clear();
});

test("a first run walks onboarding → Plan → Menu → Recipe → Cook → Box → Order (Store list) → Past weeks", async () => {
  // A clean state: nothing chosen, nothing written, nothing ordered.
  const fakes = createFakeAdapters();
  fakes.store.settings = { ...fakes.store.settings, agent: null, reach: null, store: null, postalCode: null, onboarded: false };
  fakes.store.plan = null;
  fakes.store.menus.clear();
  fakes.store.orders.clear();
  fakes.store.jobs.clear();
  location.hash = "#/menu";
  render(
    <AdaptersProvider value={fakes}>
      <App />
    </AdaptersProvider>,
  );

  // Onboarding, Welcome: a first-time person is sent there from any other screen.
  expect(await h1("Your weekly meal kit, cooked up by your own AI")).toBeInTheDocument();
  await waitFor(() => expect(location.hash).toBe("#/welcome"));
  expect(screen.getByText("Free, no subscription")).toBeInTheDocument();
  const nav = within(screen.getByRole("navigation", { name: "Main" }));
  expect(nav.queryByRole("link", { name: "Menu" })).not.toBeInTheDocument();
  press("Get started");

  // Choose your AI: Claude Code is installed and signed in (the fake), so it is chosen and Next saves it.
  expect(await h1("Which AI do you use?")).toBeInTheDocument();
  const claude = await screen.findByRole("radio", { name: /Claude Code/ });
  fireEvent.click(claude);
  await waitFor(() => expect(screen.getByRole("button", { name: "Next" })).toBeEnabled());
  press("Next");
  await waitFor(() => expect(fakes.store.settings.agent).toBe("claude"));

  // Connect Instacart: the reach check finds no Instacart tool, so the person goes on in Store-list mode.
  expect(await h1("Connect Instacart")).toBeInTheDocument();
  expect(await screen.findByText(/can't reach Instacart from here/)).toBeInTheDocument();
  press("Continue with a shopping list");
  await waitFor(() => expect(fakes.store.settings.reach?.reach).toBe("list_only"));

  // Pick your store: list-only, so the Store is a typed name with a ZIP code; Finish ends onboarding.
  expect(await h1("Where do you shop?")).toBeInTheDocument();
  expect(screen.getByText("Instacart search links will use the store name you type here.")).toBeInTheDocument();
  fireEvent.change(screen.getByLabelText("ZIP code"), { target: { value: "10001" } });
  fireEvent.change(screen.getByLabelText("Your store"), { target: { value: "Corner Grocer" } });
  press("Finish");
  await waitFor(() => expect(fakes.store.settings.onboarded).toBe(true));
  expect(fakes.store.settings.store).toEqual({ id: "corner-grocer", name: "Corner Grocer", logoUrl: null, source: "typed" });
  expect(fakes.store.settings.postalCode).toBe("10001");

  // Plan picker: every step, then save. 2 people, 3 recipes a week.
  expect(await h1("What should your Menu lean towards?")).toBeInTheDocument();
  expect(screen.getByRole("progressbar", { name: "Plan progress" })).toHaveAttribute("aria-valuenow", "1");
  press("Next");
  expect(await h1("How many are you cooking for?")).toBeInTheDocument();
  fireEvent.click(within(screen.getByRole("radiogroup", { name: "Number of people" })).getByRole("radio", { name: "2" }));
  fireEvent.click(within(screen.getByRole("radiogroup", { name: "Recipes per week" })).getByRole("radio", { name: "3" }));
  expect(screen.getByText("3 meals for 2 people per week · 6 servings")).toBeInTheDocument();
  press("Next");
  // Goals (#106): one goal, its reassurance screen, then one nutrition goal; the rest skipped.
  expect(await h1("What do you want from your dinners?")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: /Save time/ }));
  press("Next");
  expect(await h1("Your Menu will follow your goals")).toBeInTheDocument();
  press("Next");
  for (const title of ["How do you eat?", "Anything to avoid?", "Any nutrition goals?", "Which cuisines?", "Which proteins?", "What kinds of dishes?"]) {
    expect(await h1(title)).toBeInTheDocument();
    if (title === "Any nutrition goals?") fireEvent.click(screen.getByRole("button", { name: /High protein/ }));
    press(/^(Next|Skip)$/);
  }
  expect(await h1("Here's your plan")).toBeInTheDocument();
  expect(within(screen.getByRole("region", { name: "Plan summary" })).getByText("3 meals for 2 people per week")).toBeInTheDocument();
  press("Select this plan");
  await waitFor(() => expect(location.hash).toBe("#/menu"));
  expect(fakes.store.plan).toMatchObject({ people: 2, recipesPerWeek: 3, goals: ["save_time"], nutritionGoals: ["high_protein"] });

  // Menu: this week is empty; the person asks the Agent to write it and the cards arrive while the screen polls.
  const weekLabel = fixtures.weeks.find((w) => w.id === THIS_WEEK)!.label;
  expect(await h1(`Menu for ${weekLabel}`)).toBeInTheDocument();
  fireEvent.click(await screen.findByRole("button", { name: /Write my Menu/ }));
  await waitFor(() => expect(fakes.store.menus.get(THIS_WEEK)?.status).toBe("writing"));
  // The core finishes the Menu job: the cards are in, nothing picked yet.
  const writing = fakes.store.menus.get(THIS_WEEK)!;
  fakes.store.menus.set(THIS_WEEK, { ...writing, status: "ready", jobId: null, picks: [], cards: fixtures.menu.cards.map((c) => ({ ...c, cooked: false })) });
  advanceJob(fakes.store, writing.jobId!);
  await waitFor(() => expect(screen.getAllByRole("article")).toHaveLength(fixtures.menu.cards.length), { timeout: 4000 });
  expect(screen.getByText("0 of 3")).toBeInTheDocument();
  // Cards wear the badges of the Plan's nutrition goal: High protein only, never the fixture's High fiber.
  const honey = within(screen.getByRole("article", { name: "Honey Garlic Chicken" }));
  expect(within(honey.getByRole("list", { name: "Nutrition goals it meets" })).getByText("High protein · 48 g")).toBeInTheDocument();
  expect(screen.queryByText(/High fiber/)).not.toBeInTheDocument();
  // Pick the Plan's number of recipes (the cards whose full Recipe is written).
  const picks = fixtures.menu.cards.filter((c) => c.recipeStatus === "ready").slice(0, 3);
  expect(picks).toHaveLength(3);
  for (const [i, c] of picks.entries()) {
    fireEvent.click(within(screen.getByRole("article", { name: c.title })).getByRole("button", { name: `Add ${c.title}` }));
    await waitFor(() => expect(screen.getByText(`${i + 1} of 3`)).toBeInTheDocument());
  }
  expect(fakes.store.menus.get(THIS_WEEK)?.picks).toEqual(picks.map((c) => c.id));
  const rest = fixtures.menu.cards.find((c) => !picks.includes(c))!;
  expect(within(screen.getByRole("article", { name: rest.title })).getByRole("button", { name: `Add ${rest.title}` })).toBeDisabled();

  // Recipe: open the first pick from its card.
  const first = picks[0];
  follow(within(screen.getByRole("article", { name: first.title })).getByRole("link"));
  expect(await h1(first.title)).toBeInTheDocument();
  expect(screen.getByRole("radio", { name: "2" })).toHaveAttribute("aria-checked", "true");
  expect(screen.getByRole("list", { name: "In your box" })).toBeInTheDocument();

  // Cook mode: one step at a time, to the end, then mark it cooked. (Cook mode has no h1: its landmark is the
  // "Cook mode" region and each step's title.)
  follow(screen.getAllByRole("link", { name: /Start cooking/ })[0]);
  const cook = await screen.findByRole("region", { name: "Cook mode" });
  const total = fixtures.recipes.find((r) => r.id === first.id)!.steps.length;
  expect(within(cook).getByText(`Step 1 of ${total}`)).toBeInTheDocument();
  for (let i = 1; i < total; i++) press(/Next step/);
  expect(within(cook).getByText(`Step ${total} of ${total}`)).toBeInTheDocument();
  press(/Finish/);
  press(/Mark as cooked/);
  expect(await screen.findByText(/Marked as cooked/)).toBeInTheDocument();
  expect(fakes.store.menus.get(THIS_WEEK)?.cards.find((c) => c.id === first.id)?.cooked).toBe(true);

  // Box: back on the Menu, "See your box" opens this week's Box.
  follow(nav.getByRole("link", { name: "Menu" }));
  expect(await h1(`Menu for ${weekLabel}`)).toBeInTheDocument();
  follow(await screen.findByRole("link", { name: "See your box" }));
  expect(await h1("Your box")).toBeInTheDocument();
  const orderLines = fixtures.box.lines.filter((l) => !l.pantry);
  expect(await screen.findByRole("checkbox", { name: `Got ${orderLines[0].name}` })).toBeInTheDocument();

  // Order in Store-list mode: no cart fill, one Instacart search per Order line, Pantry left out.
  follow(screen.getByRole("link", { name: `Order ${orderLines.length} items on Instacart` }));
  expect(await h1("Checkout")).toBeInTheDocument();
  const list = within(await screen.findByRole("region", { name: "Store list" }));
  expect(screen.queryByRole("button", { name: /Fill my/ })).not.toBeInTheDocument();
  expect(list.getAllByRole("button", { name: /^Search .* on Instacart$/ })).toHaveLength(orderLines.length);
  for (const l of fixtures.box.lines.filter((l) => l.pantry)) expect(list.queryByText(l.name)).not.toBeInTheDocument();
  expect([...fakes.store.jobs.values()].some((j) => j.kind === "order")).toBe(false);

  // Past weeks: from the top nav; an earlier week's recipe can be brought back onto a coming week's Menu.
  follow(nav.getByRole("link", { name: "Past weeks" }));
  expect(await h1("Past weeks")).toBeInTheDocument();
  const past = fixtures.weeks.find((w) => w.kind === "past")!;
  const week = within(await screen.findByRole("region", { name: past.label }));
  const again = week.getAllByRole("button", { name: /^Cook .* again$/ })[0];
  const title = again.getAttribute("aria-label")!.replace(/^Cook (.*) again$/, "$1");
  fireEvent.click(again);
  const next = fixtures.weeks.find((w) => w.kind === "upcoming")!;
  fireEvent.click(within(await screen.findByRole("dialog")).getByRole("button", { name: `Add to Next week, ${next.label}` }));
  expect(await screen.findByRole("status")).toHaveTextContent(`${title} is on the Menu for ${next.label}.`);
  expect(fakes.store.menus.get(next.id)?.cards.map((c) => c.title)).toContain(title);
}, 30_000);

test("spec 2: goals → badges → save to the Cookbook → Cook → rate → Order → 'Did you place this order?' Yes → Past weeks shows it Ordered", async () => {
  // Onboarded with an Agent that fills the Safeway cart (the fixtures' Settings); no Plan, no Menu, no running job,
  // nothing saved or rated, the week not Ordered, nothing waiting for "Did you place this order?" (beforeEach clears the storage).
  const fakes = createFakeAdapters();
  expect(fakes.store.settings).toMatchObject({ onboarded: true, agent: "claude", reach: { reach: "full_cart_fill" } });
  fakes.store.plan = null;
  fakes.store.menus.clear();
  fakes.store.jobs.clear();
  fakes.store.cookbook.clear();
  fakes.store.ratings.clear();
  const thisWeek = fakes.store.weeks.find((w) => w.id === THIS_WEEK)!;
  expect(thisWeek.ordered).toBe(false);
  location.hash = "#/plan";
  render(
    <AdaptersProvider value={fakes}>
      <App />
    </AdaptersProvider>,
  );
  const nav = within(await screen.findByRole("navigation", { name: "Main" }));

  // Goals step: the Plan picker's goals and nutrition-goals steps, then save.
  expect(await h1("What should your Menu lean towards?")).toBeInTheDocument();
  press("Next");
  expect(await h1("How many are you cooking for?")).toBeInTheDocument();
  fireEvent.click(within(screen.getByRole("radiogroup", { name: "Number of people" })).getByRole("radio", { name: "2" }));
  fireEvent.click(within(screen.getByRole("radiogroup", { name: "Recipes per week" })).getByRole("radio", { name: "3" }));
  press("Next");
  expect(await h1("What do you want from your dinners?")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: /Eat healthier/ }));
  press("Next");
  expect(await h1("Your Menu will follow your goals")).toBeInTheDocument();
  press("Next");
  for (const title of ["How do you eat?", "Anything to avoid?", "Any nutrition goals?", "Which cuisines?", "Which proteins?", "What kinds of dishes?"]) {
    expect(await h1(title)).toBeInTheDocument();
    if (title === "Any nutrition goals?") fireEvent.click(screen.getByRole("button", { name: /High protein/ }));
    press(/^(Next|Skip)$/);
  }
  expect(await h1("Here's your plan")).toBeInTheDocument();
  press("Select this plan");
  await waitFor(() => expect(location.hash).toBe("#/menu"));
  expect(fakes.store.plan).toMatchObject({ goals: ["eat_healthier"], nutritionGoals: ["high_protein"] });

  // Badges: the written Menu's cards wear the Plan's nutrition goal, and only that one.
  const weekLabel = thisWeek.label;
  expect(await h1(`Menu for ${weekLabel}`)).toBeInTheDocument();
  fireEvent.click(await screen.findByRole("button", { name: /Write my Menu/ }));
  await waitFor(() => expect(fakes.store.menus.get(THIS_WEEK)?.status).toBe("writing"));
  const writing = fakes.store.menus.get(THIS_WEEK)!;
  fakes.store.menus.set(THIS_WEEK, { ...writing, status: "ready", jobId: null, picks: [], cards: fixtures.menu.cards.map((c) => ({ ...c, cooked: false })) });
  advanceJob(fakes.store, writing.jobId!);
  await waitFor(() => expect(screen.getAllByRole("article")).toHaveLength(fixtures.menu.cards.length), { timeout: 4000 });
  const honey = within(screen.getByRole("article", { name: "Honey Garlic Chicken" }));
  expect(within(honey.getByRole("list", { name: "Nutrition goals it meets" })).getByText("High protein · 48 g")).toBeInTheDocument();
  expect(screen.queryByText(/High fiber/)).not.toBeInTheDocument();
  const picks = fixtures.menu.cards.filter((c) => c.recipeStatus === "ready").slice(0, 3);
  for (const [i, c] of picks.entries()) {
    fireEvent.click(within(screen.getByRole("article", { name: c.title })).getByRole("button", { name: `Add ${c.title}` }));
    await waitFor(() => expect(screen.getByText(`${i + 1} of 3`)).toBeInTheDocument());
  }

  // Save to the Cookbook from the Recipe page.
  const first = picks[0];
  follow(within(screen.getByRole("article", { name: first.title })).getByRole("link"));
  expect(await h1(first.title)).toBeInTheDocument();
  const save = await screen.findByRole("button", { name: /^Save$/ });
  await waitFor(() => expect(save).toBeEnabled());
  fireEvent.click(save);
  expect(await screen.findByRole("button", { name: /^Saved$/ })).toHaveAttribute("aria-pressed", "true");
  expect(fakes.store.cookbook.get(first.id)?.source).toBe("saved");

  // Cook, then rate it 4 stars on the "Enjoy your…" screen, and mark it cooked.
  follow(screen.getAllByRole("link", { name: /Start cooking/ })[0]);
  const cook = await screen.findByRole("region", { name: "Cook mode" });
  const total = fixtures.recipes.find((r) => r.id === first.id)!.steps.length;
  for (let i = 1; i < total; i++) press(/Next step/);
  expect(within(cook).getByText(`Step ${total} of ${total}`)).toBeInTheDocument();
  press(/Finish/);
  const stars = within(screen.getByRole("radiogroup", { name: `Rate ${first.title}` }));
  fireEvent.click(stars.getByRole("radio", { name: "4 stars" }));
  await waitFor(() => expect(fakes.store.ratings.get(first.id)).toBe(4));
  press(/Mark as cooked/);
  expect(await screen.findByText(/Marked as cooked/)).toBeInTheDocument();

  // The Cookbook keeps it, saved, with its 4 stars.
  follow(nav.getByRole("link", { name: "Cookbook" }));
  expect(await h1("Cookbook")).toBeInTheDocument();
  const kept = within(await screen.findByRole("article", { name: first.title }));
  await waitFor(() => expect(kept.getByRole("radio", { name: "4 stars" })).toHaveAttribute("aria-checked", "true"));
  expect(screen.getAllByRole("article")).toHaveLength(1);

  // Order: Box → Order fills the Safeway cart (again: the fake core keeps the fixtures' earlier fill as its result); when
  // it's done, Instacart's checkout opens by itself.
  follow(nav.getByRole("link", { name: "Menu" }));
  follow(await screen.findByRole("link", { name: "See your box" }));
  expect(await h1("Your box")).toBeInTheDocument();
  const orderLines = fixtures.box.lines.filter((l) => !l.pantry);
  const toOrder = await screen.findByRole("link", { name: `Order ${orderLines.length} items on Instacart` });
  follow(toOrder);
  expect(await h1("Checkout")).toBeInTheDocument();
  fireEvent.click(await screen.findByRole("button", { name: "Fill my Safeway cart again" }));
  fireEvent.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Keep them and add my box" }));
  await waitFor(() => expect(fakes.store.opened).toHaveLength(1), { timeout: 4000 });
  expect(fakes.store.opened[0]).toMatch(/^https:\/\/www\.instacart\.com\//);
  // Not on the visit that opened Instacart: the person is still paying there.
  expect(screen.queryByRole("region", { name: "Did you place this order?" })).not.toBeInTheDocument();

  // Back to HelloFork later: the next visit to the Order asks "Did you place this order?". Yes.
  follow(nav.getByRole("link", { name: "Menu" }));
  expect(await h1(`Menu for ${weekLabel}`)).toBeInTheDocument();
  follow(await screen.findByRole("link", { name: "See your box" }));
  follow(await screen.findByRole("link", { name: `Order ${orderLines.length} items on Instacart` }));
  const placed = within(await screen.findByRole("region", { name: "Did you place this order?" }));
  fireEvent.click(placed.getByRole("button", { name: "Yes, I placed it" }));
  expect(await screen.findByText(/You marked this week as ordered/)).toBeInTheDocument();
  expect(fakes.store.weeks.find((w) => w.id === THIS_WEEK)?.ordered).toBe(true);

  // Past weeks shows this week, Ordered, before it ends (with its undo).
  follow(screen.getByRole("link", { name: "See it in Past weeks" }));
  expect(await h1("Past weeks")).toBeInTheDocument();
  const ordered = within(await screen.findByRole("region", { name: weekLabel }));
  expect(ordered.getByText(/· Ordered at Safeway$/)).toBeInTheDocument();
  expect(ordered.getByRole("button", { name: `Undo Ordered for ${weekLabel}` })).toBeInTheDocument();
}, 30_000);
