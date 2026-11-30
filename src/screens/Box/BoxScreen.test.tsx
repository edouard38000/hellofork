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
