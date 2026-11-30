// The Order screen against the test-only fake adapters (shared fixtures): the cart question before anything is
// added, the result with its checkout button, and the Store list for a list-only Agent. Links open through
// settings.openExternal, never in the app.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { OrderScreen } from "./OrderScreen";

beforeEach(() => sessionStorage.clear());

const lastOrderJob = (f: ReturnType<typeof createFakeAdapters>) => [...f.store.jobs.values()].filter((j) => j.kind === "order").at(-1);

function renderOrder(setup?: (f: ReturnType<typeof createFakeAdapters>) => void, week = "2026-W49") {
  const fakes = createFakeAdapters();
  setup?.(fakes);
  render(
    <AdaptersProvider value={fakes}>
      <OrderScreen week={week} />
    </AdaptersProvider>,
  );
  return fakes;
}

test("shows the last Order with a checkout button that opens Instacart in the browser", async () => {
  const fakes = renderOrder();
  const checkout = await screen.findByRole("button", { name: /Review and pay on Instacart/ });
  expect(screen.getByRole("heading", { level: 1, name: "Checkout" })).toBeInTheDocument();
  expect(screen.getByText(/items added to your cart/)).toBeInTheDocument();
  expect(screen.getAllByText(/HelloFork fills your cart only/).length).toBeGreaterThan(0);
  fireEvent.click(checkout);
  await waitFor(() => expect(fakes.store.opened).toEqual(["https://www.instacart.com/store/checkout_v3"]));

  const missed = within(screen.getByRole("region", { name: "Not found" }));
  fireEvent.click(missed.getAllByRole("button", { name: /^Search .* on Instacart$/ })[0]);
  await waitFor(() => expect(fakes.store.opened).toHaveLength(2));
  expect(fakes.store.opened[1]).toMatch(/^https:\/\/www\.instacart\.com\//);
});

test("a cart with items asks first, and nothing is added until the answer", async () => {
  const fakes = renderOrder((f) => f.store.orders.clear());
  fireEvent.click(await screen.findByRole("button", { name: "Fill my Safeway cart" }));

  const sheet = within(await screen.findByRole("dialog", { name: "Your cart already has items" }));
  expect(sheet.getByText("Your cart already has 2 items")).toBeInTheDocument();
  expect(sheet.getByText("Oat milk")).toBeInTheDocument();
  expect(sheet.getByText("Nothing is added until you choose.")).toBeInTheDocument();
  const job = lastOrderJob(fakes);
  expect(job?.status).toBe("waiting_for_you");

  fireEvent.click(sheet.getByRole("button", { name: "Stop" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(fakes.store.jobs.get(job!.id)?.status).toBe("cancelled");
  expect(await screen.findByText("Cancelled: nothing was added")).toBeInTheDocument();
});

test("keeping the cart's items fills it and shows the result", async () => {
  const fakes = renderOrder();
  fireEvent.click(await screen.findByRole("button", { name: "Fill my Safeway cart again" }));
  const sheet = within(await screen.findByRole("dialog"));
  fireEvent.click(sheet.getByRole("button", { name: "Keep them and add my box" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(lastOrderJob(fakes)?.status).toBe("done");
  expect(await screen.findByRole("button", { name: /Review and pay on Instacart/ })).toBeInTheDocument();
});

test("a list-only Agent gets the Store list, one search link per line", async () => {
  const fakes = renderOrder((f) => {
    f.store.settings = { ...f.store.settings, reach: { ...f.store.settings.reach!, reach: "list_only" } };
  });
  const list = within(await screen.findByRole("region", { name: "Store list" }));
  expect(screen.queryByRole("button", { name: /Fill my/ })).not.toBeInTheDocument();
  expect(list.getByText("Garlic")).toBeInTheDocument();
  fireEvent.click(list.getByRole("button", { name: "Search garlic on Instacart" }));
  await waitFor(() => expect(fakes.store.opened).toEqual(["https://www.instacart.com/store/s?k=garlic"]));
});

test("a running Order is picked up again after leaving the screen", async () => {
  const fakes = createFakeAdapters();
  fakes.store.orders.clear();
  const first = render(
    <AdaptersProvider value={fakes}>
      <OrderScreen week="2026-W49" />
    </AdaptersProvider>,
  );
  fireEvent.click(await screen.findByRole("button", { name: "Fill my Safeway cart" }));
  await screen.findByRole("dialog");
  first.unmount();
  render(
    <AdaptersProvider value={fakes}>
      <OrderScreen week="2026-W49" />
    </AdaptersProvider>,
  );
  expect(await screen.findByRole("dialog", { name: "Your cart already has items" })).toBeInTheDocument();
});
