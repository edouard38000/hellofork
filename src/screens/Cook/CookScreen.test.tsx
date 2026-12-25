// Cook mode against the test-only fake adapters (shared fixtures): stepping forward and back, a step's
// title and ingredients, starting a timer, a running timer surviving step changes (ticket #59), marking the
// Recipe cooked and keeping the screen awake.
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { onTestFinished } from "vitest";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { CookScreen, stepTimer } from "./CookScreen";

const ID = "r_honey_garlic_chicken";

function renderCook(fakes = createFakeAdapters()) {
  const view = render(
    <AdaptersProvider value={fakes}>
      <CookScreen id={ID} week="2026-W49" />
    </AdaptersProvider>,
  );
  return { fakes, ...view };
}

beforeEach(() => sessionStorage.clear());
afterEach(() => vi.useRealTimers());

test("steps forward and back, one big step at a time with its ingredients", async () => {
  renderCook();
  expect(await screen.findByText("Step 1 of 6")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Back/ })).toBeDisabled();
  const uses = () => within(screen.getByRole("complementary", { name: "Ingredients for this step" }));
  expect(uses().getByText("Garlic")).toBeInTheDocument();

  fireEvent.click(screen.getByRole("button", { name: /Next step/ }));
  expect(screen.getByText("Step 2 of 6")).toBeInTheDocument();
  expect(uses().getByText("Jasmine rice")).toBeInTheDocument();
  expect(uses().getByText("¾ cup")).toBeInTheDocument();

  fireEvent.keyDown(window, { key: "ArrowRight" });
  expect(screen.getByText("Step 3 of 6")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: /Back/ }));
  fireEvent.keyDown(window, { key: "ArrowLeft" });
  expect(screen.getByText("Step 1 of 6")).toBeInTheDocument();
});

test("the first step says what the Recipe contains that you avoid", async () => {
  const fakes = createFakeAdapters();
  fakes.store.recipes.set(ID, { ...fakes.store.recipes.get(ID)!, warnings: ["Contains soy, which you avoid."] });
  renderCook(fakes);
  expect(await screen.findByText("Contains soy, which you avoid.")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: /Next step/ }));
  expect(screen.queryByText("Contains soy, which you avoid.")).not.toBeInTheDocument();
});

test("uses the people chosen on the Recipe page", async () => {
  sessionStorage.setItem(`hellofork.people.${ID}`, "4");
  renderCook();
  await screen.findByText("Step 1 of 6");
  fireEvent.click(screen.getByRole("button", { name: /Next step/ }));
  await waitFor(() => expect(screen.getByText("1½ cups")).toBeInTheDocument());
  expect(screen.getByText(/4 servings/)).toBeInTheDocument();
});

test("starts a step's timer and counts down", async () => {
  renderCook();
  await screen.findByText("Step 1 of 6");
  expect(screen.queryByRole("timer")).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: /Next step/ }));
  const timer = screen.getByRole("timer", { name: "Timer 15 min" });
  expect(within(timer).getByText("15:00")).toBeInTheDocument();

  vi.useFakeTimers();
  fireEvent.click(within(timer).getByRole("button", { name: "Start 15 min timer" }));
  act(() => {
    vi.advanceTimersByTime(65_000);
  });
  expect(within(timer).getByText("13:55")).toBeInTheDocument();
  fireEvent.click(within(timer).getByRole("button", { name: /Pause/ }));
  expect(within(timer).getByRole("button", { name: /Resume/ })).toBeInTheDocument();
});

test("shows the step's short title above its text, and what an ingredient contains", async () => {
  renderCook();
  expect(await screen.findByRole("heading", { level: 2, name: "Prep the aromatics" })).toBeInTheDocument();
  for (let i = 0; i < 3; i++) fireEvent.click(screen.getByRole("button", { name: /Next step/ }));
  expect(screen.getByRole("heading", { level: 2, name: "Make the glaze" })).toBeInTheDocument();
  const uses = within(screen.getByRole("complementary", { name: "Ingredients for this step" }));
  expect(uses.getByText("Contains soy, wheat")).toBeInTheDocument();
});

/** A stand-in Web Audio context that counts the beeps. */
function countBeeps() {
  const beeps = { count: 0 };
  class FakeAudioContext {
    currentTime = 0;
    destination = {};
    constructor() {
      beeps.count++;
    }
    createOscillator() {
      return { frequency: { value: 0 }, connect: (n: unknown) => n, start() {}, stop() {}, onended: null };
    }
    createGain() {
      return { gain: { value: 0 }, connect: (n: unknown) => n };
    }
    close() {
      return Promise.resolve();
    }
  }
  const w = window as unknown as { AudioContext?: unknown };
  const before = w.AudioContext;
  w.AudioContext = FakeAudioContext;
  onTestFinished(() => {
    w.AudioContext = before;
  });
  return beeps;
}

test("a running timer keeps counting through Next x5 and Back x5, shows in the bar with its step, and rings once", async () => {
  const beeps = countBeeps();
  renderCook();
  await screen.findByText("Step 1 of 6");
  fireEvent.click(screen.getByRole("button", { name: /Next step/ }));
  expect(screen.getByText("Step 2 of 6")).toBeInTheDocument();

  vi.useFakeTimers();
  fireEvent.click(screen.getByRole("button", { name: "Start 15 min timer" }));
  act(() => {
    vi.advanceTimersByTime(60_000);
  });
  const bar = () => within(screen.getByRole("region", { name: "Timers" }));
  expect(bar().getByRole("button", { name: /Step 2.*14:00/ })).toBeInTheDocument();

  // Next x5: steps 3 to 6, then the finish screen; the timer keeps counting and shows on each.
  for (let i = 0; i < 5; i++) {
    fireEvent.click(screen.getByRole("button", { name: /Next step|Finish/ }));
    act(() => {
      vi.advanceTimersByTime(1000);
    });
    expect(bar().getByText("Step 2")).toBeInTheDocument();
  }
  expect(screen.getByText("Done")).toBeInTheDocument();
  expect(bar().getByRole("button", { name: /Step 2.*13:55/ })).toBeInTheDocument();

  // Back x5: back on step 2, the same timer, still running.
  for (let i = 0; i < 5; i++) {
    fireEvent.click(screen.getByRole("button", { name: /Back/ }));
    act(() => {
      vi.advanceTimersByTime(1000);
    });
  }
  expect(screen.getByText("Step 2 of 6")).toBeInTheDocument();
  const timer = screen.getByRole("timer", { name: "Timer 15 min" });
  expect(within(timer).getByText("13:50")).toBeInTheDocument();
  expect(within(timer).getByRole("button", { name: /Pause/ })).toBeInTheDocument();

  // From another step, the timer runs out: it rings once and flashes once, here and in the bar.
  fireEvent.click(screen.getByRole("button", { name: /Next step/ }));
  act(() => {
    vi.advanceTimersByTime(830_000);
  });
  expect(beeps.count).toBe(1);
  const item = bar().getByRole("button", { name: /Step 2.*Time's up/ });
  expect(item).toHaveClass("is-ringing");
  act(() => {
    vi.advanceTimersByTime(10_000);
  });
  expect(beeps.count).toBe(1);
  expect(bar().getByRole("button", { name: /Step 2.*Time's up/ })).not.toHaveClass("is-ringing");

  // The bar opens the timer's step, where it can be dismissed.
  fireEvent.click(bar().getByRole("button", { name: /Step 2/ }));
  expect(screen.getByText("Step 2 of 6")).toBeInTheDocument();
  expect(within(screen.getByRole("timer")).getByText("Time's up")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
  expect(screen.queryByRole("region", { name: "Timers" })).not.toBeInTheDocument();
  expect(within(screen.getByRole("timer")).getByText("15:00")).toBeInTheDocument();
});

test("finds a timer in the step text when the Agent gave none", () => {
  expect(stepTimer({ index: 1, text: "Simmer 8–10 minutes.", ingredientIds: [], timerMinutes: null })).toBe(600);
  expect(stepTimer({ index: 1, text: "Plate up.", ingredientIds: [], timerMinutes: null })).toBeNull();
  expect(stepTimer({ index: 1, text: "Roast.", ingredientIds: [], timerMinutes: 18 })).toBe(1080);
});

test("mark as cooked at the end is saved, and the screen is kept awake while open", async () => {
  const fakes = createFakeAdapters();
  const menu = fakes.store.menus.get("2026-W49")!;
  menu.cards = menu.cards.map((c) => ({ ...c, cooked: false }));
  const { unmount } = renderCook(fakes);
  await screen.findByText("Step 1 of 6");
  await waitFor(() => expect(fakes.store.awake).toBe(true));

  for (let i = 0; i < 5; i++) fireEvent.click(screen.getByRole("button", { name: /Next step/ }));
  fireEvent.click(screen.getByRole("button", { name: /Finish/ }));
  expect(screen.getByRole("heading", { name: /Enjoy your Honey Garlic Chicken/ })).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: /Mark as cooked/ }));
  expect(await screen.findByText(/Marked as cooked/)).toBeInTheDocument();
  expect(fakes.store.menus.get("2026-W49")!.cards.find((c) => c.id === ID)!.cooked).toBe(true);

  unmount();
  await waitFor(() => expect(fakes.store.awake).toBe(false));
});

test("the step's timer sits in the sticky bottom bar with Back and Next, so the bar never covers it (#114)", async () => {
  renderCook();
  await screen.findByText("Step 1 of 6");
  fireEvent.click(screen.getByRole("button", { name: /Next step/ }));
  const timer = screen.getByRole("timer", { name: "Timer 15 min" });
  const bar = timer.closest("footer");
  expect(bar).not.toBeNull();
  expect(bar).toHaveClass("cook-nav", "cook-nav--timer");
  expect(within(bar!).getByRole("button", { name: /Next step/ })).toBeInTheDocument();
  expect(within(bar!).getByRole("button", { name: /Back/ })).toBeInTheDocument();
  // A step without a timer keeps the plain bar.
  fireEvent.click(screen.getByRole("button", { name: /Back/ }));
  expect(screen.queryByRole("timer")).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Next step/ }).closest("footer")).not.toHaveClass("cook-nav--timer");
});

test("the \"Enjoy your…\" screen asks for a Rating and saves it (#108)", async () => {
  const { fakes } = renderCook();
  await screen.findByText("Step 1 of 6");
  for (let i = 0; i < 5; i++) fireEvent.click(screen.getByRole("button", { name: /Next step/ }));
  fireEvent.click(screen.getByRole("button", { name: /Finish/ }));
  expect(screen.getByText("How was it?")).toBeInTheDocument();
  const stars = within(screen.getByRole("radiogroup", { name: "Rate Honey Garlic Chicken" }));
  fireEvent.click(stars.getByRole("radio", { name: "5 stars" }));
  await waitFor(() => expect(fakes.store.ratings.get(ID)).toBe(5));
  expect(stars.getByRole("radio", { name: "5 stars" })).toHaveAttribute("aria-checked", "true");
});

// ticket #150: Step pictures in cook mode.
test("draws the current step's Step picture big beside its number; a step without one shows just the number (#150)", async () => {
  const fakes = createFakeAdapters();
  const r = fakes.store.recipes.get(ID)!;
  // Step 2 has no picture here (a step the core found no tool or ingredient for).
  fakes.store.recipes.set(ID, { ...r, steps: r.steps.map((s, i) => (i === 1 ? { ...s, picture: null } : s)) });
  renderCook(fakes);
  await screen.findByText("Step 1 of 6");
  const head = () => document.querySelector(".cook-step__head") as HTMLElement;

  // Step 1: the core's tool picture, decorative since the text says the same.
  const first = r.steps[0].picture;
  if (first?.kind !== "tool") throw new Error("step 1 should draw a tool");
  const pic = head().querySelector(".cook-step__picture");
  expect(pic).toHaveClass("step-picture--tool");
  expect(pic).toHaveAttribute("aria-hidden", "true");
  expect(pic!.querySelectorAll("image")).toHaveLength(1 + (first.mark ? 1 : 0) + first.ingredients.length);
  expect(head().querySelector(".cook-step__num")).toHaveTextContent("1");

  // Step 2: just the number.
  fireEvent.click(screen.getByRole("button", { name: /Next step/ }));
  expect(screen.getByText("Step 2 of 6")).toBeInTheDocument();
  expect(head().querySelector(".cook-step__picture")).toBeNull();
  expect(head().querySelector(".cook-step__num")).toHaveTextContent("2");

  // The serving step: the dish's own picture.
  for (let i = 0; i < 4; i++) fireEvent.click(screen.getByRole("button", { name: /Next step/ }));
  expect(screen.getByText("Step 6 of 6")).toBeInTheDocument();
  expect(head().querySelector(".cook-step__picture")).toHaveClass("step-picture--dish");
  expect(head().querySelector(".cook-step__picture svg.dish-picture")).not.toBeNull();

  // Big: at least three times the Recipe page's small tile on the desktop, twice it at phone width. jsdom has no layout,
  // so this reads the stylesheets; the regenerated screenshots show the real size.
  const { default: cook } = await import("./cook.css?raw");
  const { default: rx } = await import("../Recipe/recipe.css?raw");
  const widths = (css: string, cls: string) =>
    [...css.matchAll(new RegExp(`\\.${cls} \\{([^}]*)\\}`, "g"))].map((m) => Number(m[1].match(/width:\s*(\d+)px/)?.[1]));
  const small = Math.max(...widths(rx, "rx-step__picture"));
  const [desk, phone] = widths(cook, "cook-step__picture");
  expect(desk).toBeGreaterThanOrEqual(3 * small);
  expect(phone).toBeGreaterThanOrEqual(2 * small);
});
// end ticket #150
