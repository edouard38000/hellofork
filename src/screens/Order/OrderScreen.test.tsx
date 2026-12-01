// The Order screen against the test-only fake adapters (shared fixtures): the cart question before anything is
// added, the result with its checkout button, and the Store list for a list-only Agent. Links open through
// settings.openExternal, never in the app.
import { StrictMode } from "react";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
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

// Picks the Box is still missing (B5): picks whose Recipe isn't in the Box.
function addPicks(f: ReturnType<typeof createFakeAdapters>, n: number, status: "writing" | "failed") {
  // The last `n` picks lose their Recipe: out of the Box, their cards `status`.
  const menu = f.store.menus.get("2026-W49")!;
  const box = f.store.boxes.get("2026-W49")!;
  const ids = menu.picks.slice(-n);
  f.store.menus.set("2026-W49", { ...menu, cards: menu.cards.map((c) => (ids.includes(c.id) ? { ...c, recipeStatus: status } : c)) });
  f.store.boxes.set("2026-W49", { ...box, recipeIds: box.recipeIds.filter((id) => !ids.includes(id)) });
  return menu.cards.filter((c) => ids.includes(c.id));
}
const listOnly = (f: ReturnType<typeof createFakeAdapters>) => {
  f.store.settings = { ...f.store.settings, reach: { ...f.store.settings.reach!, reach: "list_only" } };
};

test("reached by URL with a pick still being written, the fill button is disabled and the Box is one link away", async () => {
  renderOrder((f) => addPicks(f, 2, "writing"));
  expect(await screen.findByText(/2 picked recipes are still being written/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Fill my Safeway cart/ })).toBeDisabled();
  expect(screen.getByRole("link", { name: /Back to your box/ })).toHaveAttribute("href", "#/box?week=2026-W49");
});

test("a list-only Agent with a pick still being written gets no Store list", async () => {
  renderOrder((f) => {
    listOnly(f);
    addPicks(f, 1, "writing");
  });
  expect(await screen.findByText(/1 picked recipe is still being written/)).toBeInTheDocument();
  expect(screen.queryByRole("region", { name: "Store list" })).not.toBeInTheDocument();
  expect(screen.getByRole("link", { name: /Back to your box/ })).toHaveAttribute("href", "#/box?week=2026-W49");
});

test("a failed pick holds the Order in both modes", async () => {
  renderOrder((f) => addPicks(f, 1, "failed"));
  expect(await screen.findByText(/1 picked recipe couldn't be written/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Fill my Safeway cart/ })).toBeDisabled();
  cleanup();
  renderOrder((f) => {
    listOnly(f);
    addPicks(f, 1, "failed");
  });
  expect(await screen.findByText(/1 picked recipe couldn't be written/)).toBeInTheDocument();
  expect(screen.queryByRole("region", { name: "Store list" })).not.toBeInTheDocument();
  expect(screen.getByRole("link", { name: /Back to your box/ })).toBeInTheDocument();
});

test("'Try again' on a failed pick writes it again from the Order screen, and the Order keeps waiting", async () => {
  let card = { id: "", title: "" };
  const fakes = renderOrder((f) => {
    [card] = addPicks(f, 1, "failed");
    // Like the core: writing a Recipe again marks its card "writing".
    const write = f.recipe.write;
    f.recipe.write = async (id) => {
      const m = f.store.menus.get("2026-W49")!;
      f.store.menus.set("2026-W49", { ...m, cards: m.cards.map((c) => (c.id === id ? { ...c, recipeStatus: "writing" as const } : c)) });
      return write(id);
    };
  });
  fireEvent.click(await screen.findByRole("button", { name: `Try again: ${card.title}` }));
  expect(await screen.findByText(/1 picked recipe is still being written/)).toBeInTheDocument();
  expect(screen.queryByText(/couldn't be written/)).not.toBeInTheDocument();
  expect([...fakes.store.jobs.values()].some((j) => j.kind === "recipe" && j.recipeId === card.id)).toBe(true);
  expect(screen.getByRole("button", { name: /Fill my Safeway cart/ })).toBeDisabled();
});

test("with every pick in the Box the fill button is enabled", async () => {
  renderOrder();
  await waitFor(() => expect(screen.getByRole("button", { name: /Fill my Safeway cart/ })).toBeEnabled());
  expect(screen.queryByRole("link", { name: /Back to your box/ })).not.toBeInTheDocument();
});

test("a write that answers before its card says 'writing' still shows the pick as being written", async () => {
  // The core answers recipe.write once the Job is queued; the card turns "writing" a moment later.
  let card = { id: "", title: "" };
  renderOrder((f) => {
    [card] = addPicks(f, 1, "failed");
  });
  fireEvent.click(await screen.findByRole("button", { name: `Try again: ${card.title}` }));
  expect(await screen.findByText(/1 picked recipe is still being written/)).toBeInTheDocument();
  // The Menu poll after the write still reads "failed": the pick stays in the waiting state.
  await new Promise((r) => setTimeout(r, 50));
  expect(screen.getByText(/1 picked recipe is still being written/)).toBeInTheDocument();
  expect(screen.queryByText(/couldn't be written/)).not.toBeInTheDocument();
});

test("a Menu that can't be read keeps the Order held", async () => {
  renderOrder((f) => {
    f.menu.getMenu = async () => {
      throw new Error("offline");
    };
  });
  expect(await screen.findByText(/Can't check your picked recipes/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Fill my Safeway cart/ })).toBeDisabled();
});

// One Fill List line can stand for several Box lines (one search): the OrderResult then has one entry per Box line,
// and the screen shows it once and counts it once, like the job's "N of M added" (ticket #75).
test("a Fill List line merged from two Box lines shows once in added and once in missed, and the count matches", async () => {
  const errors = vi.spyOn(console, "error");
  try {
    const product = { name: "Yellow onions", size: "3 lb bag" };
    const missed = (lineId: string, searchPhrase: string) => ({ lineId, searchPhrase, searchUrl: `https://www.instacart.com/store/s?k=${encodeURIComponent(searchPhrase)}` });
    renderOrder((f) => {
      const r = f.store.orders.get("2026-W49")!;
      f.store.orders.set("2026-W49", {
        ...r,
        added: [
          { lineId: "yellow onion|count", searchPhrase: "yellow onion", count: 2, product },
          { lineId: "onion|count", searchPhrase: "yellow onion", count: 2, product },
          { lineId: "jasmine rice|cup", searchPhrase: "jasmine rice", count: 1, product: null },
          // A golden-week Fill List line: no Box line ids.
          { lineId: "", searchPhrase: "chicken broth", count: 1, product: null },
          { lineId: "", searchPhrase: "lemon", count: 1, product: null },
        ],
        notFound: [missed("fresh dill|tbsp", "fresh dill"), missed("dill|tbsp", "fresh dill"), missed("", "capers"), missed("", "sumac")],
        alreadyInCart: [missed("soy sauce|tbsp", "soy sauce"), missed("soy sauce|tsp", "soy sauce")],
      });
    });

    const added = within(await screen.findByRole("region", { name: "Added" }));
    expect(added.getAllByText("Yellow onions")).toHaveLength(1);
    expect(added.getAllByRole("listitem")).toHaveLength(4);
    expect(added.getByRole("heading", { name: /Added/ })).toHaveTextContent("Added 4");
    expect(screen.getByText(/added to your cart/)).toHaveTextContent("4 items added to your cart");

    const notFound = within(screen.getByRole("region", { name: "Not found" }));
    expect(notFound.getAllByText("fresh dill")).toHaveLength(1);
    expect(notFound.getAllByRole("listitem")).toHaveLength(3);
    expect(notFound.getByRole("heading", { name: /Not found/ })).toHaveTextContent("Not found 3");

    const inCart = within(screen.getByRole("region", { name: "Already in your cart" }));
    expect(inCart.getAllByText("soy sauce")).toHaveLength(1);
    expect(inCart.getAllByRole("listitem")).toHaveLength(1);

    expect(errors.mock.calls.filter((c) => String(c[0]).includes("same key"))).toEqual([]);
  } finally {
    errors.mockRestore();
  }
});

// The Order ends on Instacart (#101): the checkout link opens by itself once, when the Order finishes.
test("when the Order finishes its checkout link opens once by itself, and not again on a later visit", async () => {
  const fakes = createFakeAdapters();
  // StrictMode, like the debug build: mount, clean up, mount again.
  const view = (
    <StrictMode>
      <AdaptersProvider value={fakes}>
        <OrderScreen week="2026-W49" />
      </AdaptersProvider>
    </StrictMode>
  );
  const first = render(view);
  fireEvent.click(await screen.findByRole("button", { name: "Fill my Safeway cart again" }));
  fireEvent.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Keep them and add my box" }));
  await waitFor(() => expect(fakes.store.opened).toEqual(["https://www.instacart.com/store/checkout_v3"]));
  // The button stays, for when the browser tab was closed.
  expect(await screen.findByRole("button", { name: /Review and pay on Instacart/ })).toBeInTheDocument();

  // A later visit that picks the same finished Order up again (its job still saved) doesn't open it again.
  const done = lastOrderJob(fakes)!;
  expect(done.status).toBe("done");
  first.unmount();
  sessionStorage.setItem("hellofork.order.job", JSON.stringify({ week: "2026-W49", id: done.id }));
  const jobsGet = vi.spyOn(fakes.jobs, "get");
  render(view);
  expect(await screen.findByRole("button", { name: /Review and pay on Instacart/ })).toBeInTheDocument();
  await waitFor(() => expect(jobsGet).toHaveBeenCalledWith(done.id));
  await new Promise((r) => setTimeout(r, 50));
  expect(fakes.store.opened).toHaveLength(1);
});

test("with no checkout link from the Agent the button still opens Instacart, at the Store's page", async () => {
  const fakes = renderOrder((f) => {
    const r = f.store.orders.get("2026-W49")!;
    f.store.orders.set("2026-W49", { ...r, checkoutUrl: null });
  });
  fireEvent.click(await screen.findByRole("button", { name: /Review and pay on Instacart/ }));
  await waitFor(() => expect(fakes.store.opened).toEqual(["https://www.instacart.com/store/safeway/storefront"]));

  // A new Order without a link lands there by itself too.
  fireEvent.click(await screen.findByRole("button", { name: "Fill my Safeway cart again" }));
  fireEvent.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Keep them and add my box" }));
  await waitFor(() => expect(fakes.store.opened).toEqual(["https://www.instacart.com/store/safeway/storefront", "https://www.instacart.com/store/safeway/storefront"]));
});

test("Demo mode keeps its Store list and never opens Instacart by itself", async () => {
  const fakes = renderOrder((f) => {
    // Even with a full-fill reach on file, Demo's Order is the Store list.
    f.store.settings = { ...f.store.settings, agent: "demo", reach: { ...f.store.settings.reach!, agent: "demo", reach: "full_cart_fill" } };
  });
  expect(await screen.findByRole("region", { name: "Store list" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /Fill my/ })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /Review and pay on Instacart/ })).not.toBeInTheDocument();
  await new Promise((r) => setTimeout(r, 50));
  expect(fakes.store.opened).toEqual([]);
});

test("Demo mode's Store list talks about demo recipes, not an Agent or a cart HelloFork fills (#114)", async () => {
  renderOrder((f) => {
    f.store.settings = { ...f.store.settings, agent: "demo", reach: { ...f.store.settings.reach!, agent: "demo", reach: "list_only" } };
  });
  const list = await screen.findByRole("region", { name: "Store list" });
  expect(list).toBeInTheDocument();
  expect(screen.getByText(/your Store list for this week's demo recipes/)).toBeInTheDocument();
  expect(screen.queryByText(/Your Agent can't fill an Instacart cart/)).not.toBeInTheDocument();
  expect(screen.queryByText(/HelloFork fills your cart only/)).not.toBeInTheDocument();
});

test("a list-only Agent's Store list still says why there is no cart", async () => {
  renderOrder((f) => {
    f.store.settings = { ...f.store.settings, agent: "codex", reach: { ...f.store.settings.reach!, agent: "codex", reach: "list_only" } };
  });
  await screen.findByRole("region", { name: "Store list" });
  expect(screen.getByText(/Your Agent can't fill an Instacart cart/)).toBeInTheDocument();
});

test("the Store list has no water line (#114)", async () => {
  renderOrder((f) => {
    f.store.settings = { ...f.store.settings, reach: { ...f.store.settings.reach!, reach: "list_only" } };
  });
  const list = within(await screen.findByRole("region", { name: "Store list" }));
  expect(list.getByText("Garlic")).toBeInTheDocument();
  expect(list.queryByText(/water/i)).not.toBeInTheDocument();
});
