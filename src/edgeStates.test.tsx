// Edge states through the whole App (ticket #63, the parity list): each state is reached by URL against the
// test-only fake adapters, set up the way the core leaves it (crates/hellofork-core/tests/it/edge_states.rs walks the
// same states through the core). Covered: an empty Menu with and without a Plan, a Menu failed because the Agent
// isn't installed (also after a reload), the Store step with no stores, the Order screen with a pick still being
// written, and the Menu a restart cut off.
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { App } from "./App";
import { AdaptersProvider } from "./adapters";
import { createFakeAdapters } from "./adapters/fake";
import { addJob, advanceJob } from "./adapters/fixtures";
import type { Menu } from "./contract";

type Fakes = ReturnType<typeof createFakeAdapters>;

// The core's words (crates/hellofork-core: agent/runner.rs for a missing Agent, jobs::CLOSED_WHILE_RUNNING).
const NOT_INSTALLED = "Claude Code is not installed (no `claude` on PATH or in the usual install folders).";
const CLOSED_WHILE_RUNNING = "HelloFork was closed while this ran; try again";

// A coming week the fixtures hold no Menu for.
const WEEK = "2026-W51";

afterEach(() => {
  location.hash = "";
  vi.useRealTimers();
});

function renderApp(hash: string, fakes: Fakes = createFakeAdapters()) {
  location.hash = hash;
  const view = render(
    <AdaptersProvider value={fakes}>
      <App />
    </AdaptersProvider>,
  );
  return { fakes, ...view };
}

function setMenu(fakes: Fakes, patch: Partial<Menu>) {
  const base: Menu = { week: WEEK, status: "empty", cards: [], picks: [], pickLimit: 3, jobId: null, error: null, suggestedPicks: [], note: null };
  fakes.store.menus.set(WEEK, { ...base, ...patch });
}

/** Lets the Menu screen's 1-second poll run once. */
async function poll() {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(1100);
  });
}

test("empty Menu without a Plan: nothing to write, the Plan picker is one link away", async () => {
  const fakes = createFakeAdapters();
  fakes.store.plan = null;
  renderApp(`#/menu?week=${WEEK}`, fakes);
  expect(await screen.findByRole("heading", { name: "No Menu for this week yet" })).toBeInTheDocument();
  expect(screen.getByText(/Pick your plan first/)).toBeInTheDocument();
  expect(screen.getByRole("link", { name: "Choose your plan" })).toHaveAttribute("href", "#/plan");
  expect(screen.queryByRole("button", { name: /Write my Menu/ })).not.toBeInTheDocument();
});

test("empty Menu with a Plan: Write my Menu starts the Agent", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const { fakes } = renderApp(`#/menu?week=${WEEK}`);
  expect(await screen.findByRole("heading", { name: "No Menu for this week yet" })).toBeInTheDocument();
  expect(screen.queryByRole("link", { name: "Choose your plan" })).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: /Write my Menu/ }));
  expect(await screen.findByRole("status")).toHaveTextContent("Writing your cards");
  expect(fakes.store.menus.get(WEEK)?.status).toBe("writing");
});

test("Menu failed because the Agent isn't installed: the reason shows, and again after a reload", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const fakes = createFakeAdapters();
  // Like the core without an Agent: the job is saved writing, then fails at once and the Menu carries its reason.
  fakes.menu.writeMenu = async (week) => {
    const job = addJob(fakes.store, { kind: "menu", status: "writing", stepLabel: "Your Agent is writing 9 recipes", week });
    advanceJob(fakes.store, job.id, { status: "failed", stepLabel: "Your Agent couldn't finish", error: NOT_INSTALLED });
    setMenu(fakes, { status: "failed", error: NOT_INSTALLED });
    return job;
  };
  const { unmount } = renderApp(`#/menu?week=${WEEK}`, fakes);
  fireEvent.click(await screen.findByRole("button", { name: /Write my Menu/ }));
  await poll();
  expect(await screen.findByRole("heading", { name: "Your Agent couldn't write this Menu" })).toBeInTheDocument();
  expect(screen.getByText(NOT_INSTALLED)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Try again/ })).toBeEnabled();

  // A reload: no job in hand, the reason comes with the Menu.
  unmount();
  renderApp(`#/menu?week=${WEEK}`, fakes);
  expect(await screen.findByText(NOT_INSTALLED)).toBeInTheDocument();
  expect(screen.getByRole("heading", { name: "Your Agent couldn't write this Menu" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Try again/ })).toBeEnabled();
});

test("Store step with no stores at the ZIP code: says so and saves nothing", async () => {
  const fakes = createFakeAdapters();
  // Onboarding before a Store; the Agent finds no grocer at this ZIP code (the core's empty listing).
  fakes.store.settings = { ...fakes.store.settings, onboarded: false, postalCode: null, store: null };
  fakes.agent.listStores = async (_kind, postalCode) => ({ stores: [], addressPostalCode: postalCode });
  renderApp("#/store", fakes);
  const zip = await screen.findByLabelText("ZIP code");
  fireEvent.change(zip, { target: { value: "99950" } });
  fireEvent.click(screen.getByRole("button", { name: /Find stores/ }));
  expect(await screen.findByText("No stores found near 99950")).toBeInTheDocument();
  expect(screen.queryByRole("radio")).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Finish" })).toBeDisabled();
  expect(fakes.store.settings.store).toBeNull();
  expect(fakes.store.settings.onboarded).toBe(false);
});

test("Order screen opened by URL with a pick still being written: the hold shows and the fill is disabled", async () => {
  const fakes = createFakeAdapters();
  // The last pick has no Recipe yet: its card is writing and it isn't in the Box.
  const menu = fakes.store.menus.get("2026-W49")!;
  const box = fakes.store.boxes.get("2026-W49")!;
  const unwritten = menu.picks.at(-1)!;
  fakes.store.menus.set("2026-W49", { ...menu, cards: menu.cards.map((c) => (c.id === unwritten ? { ...c, recipeStatus: "writing" } : c)) });
  fakes.store.boxes.set("2026-W49", { ...box, recipeIds: box.recipeIds.filter((id) => id !== unwritten) });
  const start = vi.fn(fakes.order.start);
  fakes.order.start = start;
  renderApp("#/order?week=2026-W49", fakes);
  expect(await screen.findByText(/1 picked recipe is still being written/)).toBeInTheDocument();
  const fill = screen.getByRole("button", { name: /Fill my Safeway cart/ });
  expect(fill).toBeDisabled();
  fireEvent.click(fill);
  expect(start).not.toHaveBeenCalled();
  expect(screen.getByRole("link", { name: /Back to your box/ })).toHaveAttribute("href", "#/box?week=2026-W49");
});

test("Menu after a restart cut its writing off: failed with the reason, and Try again writes it again", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const fakes = createFakeAdapters();
  // As the core leaves it at the next start: the job failed with the restart reason, the Menu failed naming no job.
  addJob(fakes.store, { kind: "menu", status: "failed", stepLabel: "Stopped", week: WEEK, error: CLOSED_WHILE_RUNNING });
  setMenu(fakes, { status: "failed", error: CLOSED_WHILE_RUNNING });
  const writeMenu = vi.fn(fakes.menu.writeMenu);
  fakes.menu.writeMenu = writeMenu;
  renderApp(`#/menu?week=${WEEK}`, fakes);
  const empty = await screen.findByRole("region", { name: "Your Agent couldn't write this Menu" });
  expect(within(empty).getByText(CLOSED_WHILE_RUNNING)).toBeInTheDocument();
  fireEvent.click(within(empty).getByRole("button", { name: /Try again/ }));
  expect(await screen.findByRole("status")).toHaveTextContent("Writing your cards");
  expect(writeMenu).toHaveBeenCalledWith(WEEK);
  expect(fakes.store.menus.get(WEEK)?.status).toBe("writing");
});
