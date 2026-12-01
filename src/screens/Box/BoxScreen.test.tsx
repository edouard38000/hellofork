// The Box screen against the test-only fake adapters (shared fixtures): Order lines and Pantry items apart,
// moving a line between them, ticking the checklist.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { BoxScreen } from "./BoxScreen";

function renderBox(week?: string) {
  const fakes = createFakeAdapters();
  render(
    <AdaptersProvider value={fakes}>
      <BoxScreen week={week} />
    </AdaptersProvider>,
  );
  return fakes;
}

const section = (name: RegExp) => within(screen.getByRole("region", { name }));
const rowOf = (name: string) => screen.getByText(name).closest("li") as HTMLElement;

test("lists the Order lines and the Pantry items apart, for this week by default", async () => {
  renderBox();
  expect(await screen.findByText("Boneless skinless chicken breasts")).toBeInTheDocument();
  expect(screen.getByRole("heading", { level: 1, name: "Your box" })).toBeInTheDocument();
  expect(screen.getByText("Nov 30 – Dec 6")).toBeInTheDocument();

  const order = section(/In your order/);
  const pantry = section(/Pantry items/);
  expect(order.getByText("Garlic")).toBeInTheDocument();
  expect(order.getByText("5 cloves")).toBeInTheDocument();
  expect(order.queryByText("Salt")).not.toBeInTheDocument();
  expect(pantry.getByText("Salt")).toBeInTheDocument();
  expect(pantry.getByText("Honey")).toBeInTheDocument();
  // Each line says which picked Recipes use it.
  expect(within(rowOf("Garlic")).getByText(/Honey Garlic Chicken/)).toBeInTheDocument();
  expect(screen.getByRole("link", { name: /Order 26 items on Instacart/ })).toHaveAttribute("href", "#/order?week=2026-W49");
});

test("moving a line to the Pantry takes it out of the Order, and back", async () => {
  const fakes = renderBox("2026-W49");
  await screen.findByText("Garlic");

  fireEvent.click(within(rowOf("Garlic")).getByRole("button", { name: "Have Garlic: move to Pantry" }));
  await waitFor(() => expect(section(/Pantry items/).getByText("Garlic")).toBeInTheDocument());
  expect(section(/In your order/).queryByText("Garlic")).not.toBeInTheDocument();
  expect(fakes.store.boxes.get("2026-W49")?.lines.find((l) => l.name === "Garlic")?.pantry).toBe(true);
  expect(screen.getByRole("link", { name: /Order 25 items/ })).toBeInTheDocument();

  fireEvent.click(within(rowOf("Salt")).getByRole("button", { name: "Add Salt to order" }));
  await waitFor(() => expect(section(/In your order/).getByText("Salt")).toBeInTheDocument());
});

test("ticking a line marks it on the checklist", async () => {
  renderBox("2026-W49");
  await screen.findByText("Jasmine rice");
  const tick = within(rowOf("Jasmine rice")).getByRole("checkbox", { name: "Got Jasmine rice" });
  expect(tick).toHaveAttribute("aria-checked", "false");
  fireEvent.click(tick);
  await waitFor(() => expect(within(rowOf("Jasmine rice")).getByRole("checkbox")).toHaveAttribute("aria-checked", "true"));
  expect(screen.getByText("2 of 26 ticked")).toBeInTheDocument();
});

test("a pick still being written holds the Order until its ingredients are in the box", async () => {
  const fakes = createFakeAdapters();
  const menu = fakes.store.menus.get("2026-W49")!;
  const extra = menu.cards.find((c) => !menu.picks.includes(c.id))!;
  fakes.store.menus.set("2026-W49", { ...menu, picks: [...menu.picks, extra.id] });
  render(
    <AdaptersProvider value={fakes}>
      <BoxScreen week="2026-W49" />
    </AdaptersProvider>,
  );
  expect(await screen.findByText(/1 picked recipe is still being written/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Waiting for 1 recipe/ })).toBeDisabled();
  expect(screen.queryByRole("link", { name: /Order \d+ items/ })).not.toBeInTheDocument();
});

test("a pick whose recipe failed to write blocks the Order without waiting on it", async () => {
  const fakes = createFakeAdapters();
  const menu = fakes.store.menus.get("2026-W49")!;
  const extra = menu.cards.find((c) => !menu.picks.includes(c.id))!;
  fakes.store.menus.set("2026-W49", {
    ...menu,
    cards: menu.cards.map((c) => (c.id === extra.id ? { ...c, recipeStatus: "failed" as const } : c)),
    picks: [...menu.picks, extra.id],
  });
  render(
    <AdaptersProvider value={fakes}>
      <BoxScreen week="2026-W49" />
    </AdaptersProvider>,
  );
  expect(await screen.findByText(/1 picked recipe couldn't be written/)).toBeInTheDocument();
  expect(screen.queryByText(/still being written/)).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: /1 recipe missing/ })).toBeDisabled();
  expect(screen.queryByRole("link", { name: /Order \d+ items/ })).not.toBeInTheDocument();
});

test("the Box picks up a recipe once it's written, then the Order comes back", async () => {
  const fakes = createFakeAdapters();
  const menu = fakes.store.menus.get("2026-W49")!;
  const extra = menu.cards.find((c) => !menu.picks.includes(c.id))!;
  fakes.store.menus.set("2026-W49", { ...menu, picks: [...menu.picks, extra.id] });
  render(
    <AdaptersProvider value={fakes}>
      <BoxScreen week="2026-W49" />
    </AdaptersProvider>,
  );
  expect(await screen.findByRole("button", { name: /Waiting for 1 recipe/ })).toBeDisabled();
  const box = fakes.store.boxes.get("2026-W49")!;
  fakes.store.boxes.set("2026-W49", { ...box, recipeIds: [...box.recipeIds, extra.id] });
  expect(await screen.findByRole("link", { name: /Order \d+ items/ }, { timeout: 6000 })).toBeInTheDocument();
  expect(screen.queryByText(/still being written/)).not.toBeInTheDocument();
}, 10000);

// Picks the Box is still missing (B4): picks whose Recipe isn't in the Box.
function addPicks(fakes: ReturnType<typeof createFakeAdapters>, n: number, status: "writing" | "failed") {
  // The last `n` picks lose their Recipe: out of the Box, their cards `status`.
  const menu = fakes.store.menus.get("2026-W49")!;
  const box = fakes.store.boxes.get("2026-W49")!;
  const ids = menu.picks.slice(-n);
  fakes.store.menus.set("2026-W49", { ...menu, cards: menu.cards.map((c) => (ids.includes(c.id) ? { ...c, recipeStatus: status } : c)) });
  fakes.store.boxes.set("2026-W49", { ...box, recipeIds: box.recipeIds.filter((id) => !ids.includes(id)) });
  return menu.cards.filter((c) => ids.includes(c.id));
}
// Every Box line moved to the Pantry, so the Order has nothing to buy.
function allPantry(fakes: ReturnType<typeof createFakeAdapters>) {
  const box = fakes.store.boxes.get("2026-W49")!;
  fakes.store.boxes.set("2026-W49", { ...box, lines: box.lines.map((l) => ({ ...l, pantry: true })) });
}

test("with unwritten picks the Box shows the waiting state, never 'Nothing to buy'", async () => {
  const fakes = createFakeAdapters();
  allPantry(fakes);
  addPicks(fakes, 2, "writing");
  render(
    <AdaptersProvider value={fakes}>
      <BoxScreen week="2026-W49" />
    </AdaptersProvider>,
  );
  expect(await screen.findByText(/2 picked recipes are still being written/)).toBeInTheDocument();
  expect(screen.queryByText(/Nothing to buy/)).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Waiting for 2 recipes/ })).toBeDisabled();
});

test("with a failed pick the Box never says 'Nothing to buy' either", async () => {
  const fakes = createFakeAdapters();
  allPantry(fakes);
  addPicks(fakes, 1, "failed");
  render(
    <AdaptersProvider value={fakes}>
      <BoxScreen week="2026-W49" />
    </AdaptersProvider>,
  );
  expect(await screen.findByText(/1 picked recipe couldn't be written/)).toBeInTheDocument();
  expect(screen.queryByText(/Nothing to buy/)).not.toBeInTheDocument();
});

test("'Nothing to buy' shows once every pick is written and every line is a Pantry item", async () => {
  const fakes = createFakeAdapters();
  allPantry(fakes);
  render(
    <AdaptersProvider value={fakes}>
      <BoxScreen week="2026-W49" />
    </AdaptersProvider>,
  );
  expect(await screen.findByText("Nothing to buy: every item is in your Pantry.")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Nothing to order/ })).toBeDisabled();
  expect(screen.queryByText(/still being written|couldn't be written/)).not.toBeInTheDocument();
});

test("a failed pick offers 'Try again', which asks the Agent to write it again", async () => {
  const fakes = createFakeAdapters();
  const [card] = addPicks(fakes, 1, "failed");
  render(
    <AdaptersProvider value={fakes}>
      <BoxScreen week="2026-W49" />
    </AdaptersProvider>,
  );
  fireEvent.click(await screen.findByRole("button", { name: `Try again: ${card.title}` }));
  await waitFor(() => expect([...fakes.store.jobs.values()].some((j) => j.kind === "recipe" && j.recipeId === card.id)).toBe(true));
});

test("water is never a line: not in the Pantry items, not in the Order, nothing to add (#114)", async () => {
  // The core leaves water out of the Box (crates/hellofork-core tests: week_box, shopping); the screen shows the
  // core's Box as it is, so neither list has a Water row nor an "Add Water to order" button.
  renderBox();
  await screen.findByText("Boneless skinless chicken breasts");
  expect(section(/Pantry items/).queryByText(/water/i)).not.toBeInTheDocument();
  expect(section(/In your order/).queryByText(/water/i)).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /water/i })).not.toBeInTheDocument();
});

test("each line shows its ingredient's icon from the bundled set (ticket #104)", async () => {
  renderBox();
  await screen.findByText("Garlic");
  const icon = (name: string) => rowOf(name).querySelector("img.food-icon")?.getAttribute("src") ?? "";
  expect(icon("Garlic")).toMatch(/garlic\.svg|^data:image\/svg/);
  expect(icon("Boneless skinless chicken breasts")).toMatch(/chicken\.svg|^data:image\/svg/);
  expect(icon("Garlic")).not.toBe(icon("Honey"));
});

const priceLine = () => screen.getByLabelText("Price estimate");

test("the Box shows its Price estimate, total and per serving, partial when a line can't be priced (#107)", async () => {
  renderBox("2026-W49");
  await screen.findByText("Garlic");
  expect(priceLine()).toHaveTextContent("$28.90 for the week · $4.82 per serving · partial estimate");
  expect(priceLine()).toHaveTextContent("Instacart shows the real total.");
});

test("Pantry items stay out of the Price estimate until they are added to the order (#107)", async () => {
  renderBox("2026-W49");
  await screen.findByText("Sugar");
  // Sugar is a Pantry item with a price ($1.01): not counted.
  expect(priceLine()).toHaveTextContent("$28.90 for the week");
  fireEvent.click(within(rowOf("Sugar")).getByRole("button", { name: "Add Sugar to order" }));
  await waitFor(() => expect(priceLine()).toHaveTextContent("$29.91 for the week"));
  // Garlic ($0.27) moved to the Pantry comes off the total.
  fireEvent.click(within(rowOf("Garlic")).getByRole("button", { name: "Have Garlic: move to Pantry" }));
  await waitFor(() => expect(priceLine()).toHaveTextContent("$29.64 for the week · $4.94 per serving · partial estimate"));
});
