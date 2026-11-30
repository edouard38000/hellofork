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
