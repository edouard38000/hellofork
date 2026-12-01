// Past weeks against the test-only fake adapters: earlier weeks with their picks, cooked marks and Order, a past
// Recipe opening through the recipe route, and "Cook again" putting it on the chosen week's Menu.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { fixtures } from "../../adapters/fixtures";
import { PastWeeksScreen } from "./PastWeeksScreen";

function renderPast(setup?: (fakes: ReturnType<typeof createFakeAdapters>) => void) {
  const fakes = createFakeAdapters();
  fakes.store.orders.set("2026-W48", { ...fixtures.orderResult, week: "2026-W48" });
  setup?.(fakes);
  render(
    <AdaptersProvider value={fakes}>
      <PastWeeksScreen />
    </AdaptersProvider>,
  );
  return fakes;
}

test("lists earlier weeks with their picks, cooked marks and Order", async () => {
  renderPast();
  expect(screen.getByRole("heading", { level: 1, name: "Past weeks" })).toBeInTheDocument();
  const week = within(await screen.findByRole("region", { name: "Nov 23 – 29" }));
  expect(week.getByText("3 recipes · 1 cooked · Ordered at Safeway")).toBeInTheDocument();
  const cards = week.getAllByRole("article");
  expect(cards.map((c) => c.getAttribute("aria-label"))).toEqual(["Honey Garlic Chicken", "Black Bean & Sweet Potato Tacos", "Lemon Butter Salmon"]);
  expect(within(cards[0]).getByText("Cooked")).toBeInTheDocument();
  expect(within(cards[1]).queryByText("Cooked")).not.toBeInTheDocument();
  // This week and the coming ones aren't Past weeks.
  expect(screen.queryByRole("region", { name: "Nov 30 – Dec 6" })).not.toBeInTheDocument();
});

test("a past Recipe opens through the recipe route", async () => {
  renderPast();
  const card = await screen.findByRole("article", { name: "Honey Garlic Chicken" });
  expect(within(card).getByRole("link")).toHaveAttribute("href", "#/recipe/r_honey_garlic_chicken?week=2026-W48");
});

test("cook again puts the Recipe on the chosen week's Menu", async () => {
  const fakes = renderPast();
  fireEvent.click(await screen.findByRole("button", { name: "Cook Lemon Butter Salmon again" }));
  const sheet = within(await screen.findByRole("dialog", { name: "Cook Lemon Butter Salmon again" }));
  const weeks = sheet.getAllByRole("button", { name: /^Add to/ });
  expect(weeks.map((b) => b.getAttribute("aria-label"))).toEqual([
    "Add to This week, Nov 30 – Dec 6",
    "Add to Next week, Dec 7 – 13",
    "Add to In 2 weeks, Dec 14 – 20",
  ]);
  fireEvent.click(sheet.getByRole("button", { name: "Add to In 2 weeks, Dec 14 – 20" }));

  const status = await screen.findByRole("status");
  expect(status).toHaveTextContent("Lemon Butter Salmon is on the Menu for Dec 14 – 20.");
  expect(within(status).getByRole("link", { name: "See that Menu" })).toHaveAttribute("href", "#/menu?week=2026-W51");
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  const menu = fakes.store.menus.get("2026-W51");
  expect(menu?.cards.map((c) => c.id)).toEqual(["r_lemon_butter_salmon"]);
  expect(menu?.cards[0].cooked).toBe(false);
  // No Agent run: no job was started.
  expect([...fakes.store.jobs.values()].filter((j) => j.week === "2026-W51")).toEqual([]);
});

test("cook again onto a week that already has the card says so, with a link, and adds nothing", async () => {
  const fakes = renderPast((f) => {
    const thisWeek = f.store.menus.get("2026-W49")!;
    const salmon = thisWeek.cards.find((c) => c.id === "r_lemon_butter_salmon")!;
    f.store.menus.set("2026-W50", { ...thisWeek, week: "2026-W50", picks: [], cards: [{ ...salmon, cooked: false }] });
  });
  let adds = 0;
  const addToWeek = fakes.menu.addToWeek;
  fakes.menu.addToWeek = async (...args) => {
    adds += 1;
    return addToWeek(...args);
  };
  fireEvent.click(await screen.findByRole("button", { name: "Cook Lemon Butter Salmon again" }));
  const sheet = within(await screen.findByRole("dialog"));
  fireEvent.click(sheet.getByRole("button", { name: "Add to Next week, Dec 7 – 13" }));

  const status = await screen.findByRole("status");
  expect(status).toHaveTextContent("Lemon Butter Salmon is already on the Menu for Dec 7 – 13.");
  expect(within(status).getByRole("link", { name: "See that Menu" })).toHaveAttribute("href", "#/menu?week=2026-W50");
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(adds).toBe(0);
  expect(fakes.store.menus.get("2026-W50")?.cards.map((c) => c.id)).toEqual(["r_lemon_butter_salmon"]);
});

test("a refused re-add says why and keeps the sheet open", async () => {
  renderPast((fakes) => {
    fakes.menu.addToWeek = async () => {
      throw new Error("a past week's Menu can't change");
    };
  });
  fireEvent.click(await screen.findByRole("button", { name: "Cook Honey Garlic Chicken again" }));
  const sheet = within(await screen.findByRole("dialog"));
  fireEvent.click(sheet.getByRole("button", { name: "Add to Next week, Dec 7 – 13" }));
  await waitFor(() => expect(sheet.getByRole("alert")).toHaveTextContent("a past week's Menu can't change"));
  expect(sheet.getByRole("button", { name: "Add to Next week, Dec 7 – 13" })).toBeEnabled();
});

test("a stopped Order says so, and a card without its full Recipe can't come back", async () => {
  renderPast((fakes) => {
    fakes.store.orders.set("2026-W48", { ...fixtures.orderResult, week: "2026-W48", complete: false });
    // Not marked Ordered: the stopped Order says so.
    fakes.store.weeks = fakes.store.weeks.map((w) => (w.id === "2026-W48" ? { ...w, ordered: false, orderedAt: null } : w));
    const menu = fakes.store.menus.get("2026-W49")!;
    fakes.store.menus.set("2026-W49", { ...menu, cards: menu.cards.map((c) => (c.id === "r_sweet_potato_tacos" ? { ...c, recipeStatus: "failed" } : c)) });
  });
  expect(await screen.findByText("3 recipes · 1 cooked · Order at Safeway stopped partway")).toBeInTheDocument();
  await waitFor(() => expect(screen.getByRole("button", { name: "Cook Honey Garlic Chicken again" })).toBeEnabled());
  expect(screen.getByRole("button", { name: "Cook Black Bean & Sweet Potato Tacos again" })).toBeDisabled();
});

test("no past weeks yet points at this week's Menu", async () => {
  renderPast((fakes) => {
    fakes.store.weeks = fakes.store.weeks.filter((w) => w.kind !== "past");
  });
  expect(await screen.findByRole("heading", { name: "No past weeks yet" })).toBeInTheDocument();
  expect(screen.getByRole("link", { name: "Go to this week's Menu" })).toHaveAttribute("href", "#/menu");
});

// Ordered weeks (#112): the person can take back an Ordered mark from Past weeks.
test("an Ordered week can be marked as not ordered again", async () => {
  const fakes = renderPast();
  const week = within(await screen.findByRole("region", { name: "Nov 23 – 29" }));
  expect(week.getByText("3 recipes · 1 cooked · Ordered at Safeway")).toBeInTheDocument();
  fireEvent.click(week.getByRole("button", { name: "Undo Ordered for Nov 23 – 29" }));
  expect(await screen.findByText("Nov 23 – 29 is no longer marked as ordered.")).toBeInTheDocument();
  expect(fakes.store.weeks.find((w) => w.id === "2026-W48")).toMatchObject({ ordered: false, orderedAt: null });
  // Still a Past week (it is over), with its cart fill but no Ordered mark and no undo.
  const after = within(await screen.findByRole("region", { name: "Nov 23 – 29" }));
  await waitFor(() => expect(after.getByText("3 recipes · 1 cooked · Cart filled at Safeway")).toBeInTheDocument());
  expect(after.queryByRole("button", { name: /Undo Ordered/ })).not.toBeInTheDocument();
});

test("this week shows once it is Ordered, and leaves again when the mark is undone", async () => {
  const fakes = renderPast((f) => {
    f.store.weeks = f.store.weeks.map((w) => (w.id === "2026-W49" ? { ...w, ordered: true, orderedAt: "2026-11-30T12:00:00Z" } : w));
  });
  const week = within(await screen.findByRole("region", { name: "Nov 30 – Dec 6" }));
  expect(week.getByText(/· Ordered at Safeway$/)).toBeInTheDocument();
  fireEvent.click(week.getByRole("button", { name: "Undo Ordered for Nov 30 – Dec 6" }));
  await waitFor(() => expect(screen.queryByRole("region", { name: "Nov 30 – Dec 6" })).not.toBeInTheDocument());
  expect(screen.getByRole("region", { name: "Nov 23 – 29" })).toBeInTheDocument();
  expect(fakes.store.weeks.find((w) => w.id === "2026-W49")?.ordered).toBe(false);
});

test("an Ordered week with no Order run just says Ordered", async () => {
  renderPast((f) => f.store.orders.delete("2026-W48"));
  const week = within(await screen.findByRole("region", { name: "Nov 23 – 29" }));
  expect(week.getByText("3 recipes · 1 cooked · Ordered")).toBeInTheDocument();
});

test("each past Recipe can be rated from its card, and the same dish in another week agrees (#108)", async () => {
  const fakes = renderPast((f) => {
    // A second past week: the fake shows the same cards in both, so the chicken is there twice.
    f.store.weeks.unshift({ ...f.store.weeks[0], id: "2026-W47", label: "Nov 16 – 22", ordered: false, orderedAt: null });
  });
  const cards = await screen.findAllByRole("article", { name: "Honey Garlic Chicken" });
  expect(cards).toHaveLength(2);
  const [first, second] = cards.map((c) => within(within(c).getByRole("radiogroup", { name: "Rate Honey Garlic Chicken" })));
  fireEvent.click(first.getByRole("radio", { name: "2 stars" }));
  await waitFor(() => expect(fakes.store.ratings.get("r_honey_garlic_chicken")).toBe(2));
  expect(first.getByRole("radio", { name: "2 stars" })).toHaveAttribute("aria-checked", "true");
  await waitFor(() => expect(second.getByRole("radio", { name: "2 stars" })).toHaveAttribute("aria-checked", "true"));
  expect(second.getByRole("radio", { name: "3 stars" })).toHaveAttribute("aria-checked", "false");
});
