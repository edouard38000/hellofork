// The Phone companion's screens at phone width (390 x 844, an iPhone 15): Menu, recipe page, cook mode and the Box
// checklist render in phone mode with the phone navigation; Order, the Plan picker and onboarding stay on the
// computer; cook mode keeps the screen on with NoSleep.js (plain HTTP has no Wake Lock) and never asks the core.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { App } from "../../App";
import { AdaptersProvider, isPhone } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { setPhone } from "../../adapters/transport";

const noSleep = vi.hoisted(() => ({ enable: vi.fn(() => Promise.resolve()), disable: vi.fn() }));
vi.mock("nosleep.js", () => ({
  default: vi.fn(function NoSleep() {
    return noSleep;
  }),
}));

const ID = "r_honey_garlic_chicken";

function renderPhone(hash: string) {
  location.hash = hash;
  const fakes = createFakeAdapters();
  // Onboarding isn't finished in this store: the phone must not send anyone to it.
  fakes.store.settings = { ...fakes.store.settings, onboarded: false };
  render(
    <AdaptersProvider value={fakes}>
      <App />
    </AdaptersProvider>,
  );
  return fakes;
}

const phoneNav = () => within(screen.getByRole("navigation", { name: "Main" }));

beforeEach(() => {
  setPhone(true);
  Object.assign(window, { innerWidth: 390, innerHeight: 844 });
  window.dispatchEvent(new Event("resize"));
  noSleep.enable.mockClear();
  noSleep.disable.mockClear();
});

afterEach(() => {
  setPhone(null);
  location.hash = "";
  Object.assign(window, { innerWidth: 1024, innerHeight: 768 });
});

test("a browser opened through the QR code is in phone mode", () => {
  setPhone(null);
  expect(isPhone()).toBe(false);
  history.replaceState(null, "", "/?token=abc#/menu");
  expect(isPhone()).toBe(true);
  history.replaceState(null, "", "/");
  sessionStorage.clear();
  expect(isPhone()).toBe(false);
});

test("Menu: this week's cards, phone navigation only, no Plan editing", async () => {
  renderPhone("#/menu");
  expect(await screen.findByRole("heading", { level: 1, name: "Menu for Nov 30 – Dec 6" })).toBeInTheDocument();
  expect(await screen.findByRole("article", { name: "Honey Garlic Chicken" })).toBeInTheDocument();
  expect(phoneNav().getAllByRole("link").map((l) => l.textContent)).toEqual(["Menu", "Your box"]);
  expect(screen.queryByRole("link", { name: "Edit plan" })).not.toBeInTheDocument();
  expect(location.hash).toBe("#/menu");
});

test("recipe page: ingredients, steps and the way into cook mode", async () => {
  renderPhone(`#/recipe/${ID}?week=2026-W49`);
  expect(await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" })).toBeInTheDocument();
  expect(screen.getAllByRole("link", { name: /Start cooking/ })[0]).toHaveAttribute("href", `#/cook/${ID}?week=2026-W49`);
});

test("cook mode: one step at a time, the screen kept on with NoSleep.js from the first tap", async () => {
  const fakes = renderPhone(`#/cook/${ID}?week=2026-W49`);
  expect(await screen.findByText("Step 1 of 6")).toBeInTheDocument();
  expect(noSleep.enable).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: /Next step/ }));
  expect(screen.getByText("Step 2 of 6")).toBeInTheDocument();
  expect(noSleep.enable).toHaveBeenCalledTimes(1);
  // `recipe.keepAwake` is desktop-only: the phone never asks for it.
  await new Promise((r) => setTimeout(r, 20));
  expect(fakes.store.awake).toBe(false);
});

test("Box checklist: tick items in the shop; the Order stays on the computer", async () => {
  const fakes = renderPhone("#/box?week=2026-W49");
  expect(await screen.findByText("Boneless skinless chicken breasts")).toBeInTheDocument();
  expect(screen.queryByRole("link", { name: /Order .* on Instacart/ })).not.toBeInTheDocument();
  expect(screen.getByText(/Order these items from HelloFork on your computer/)).toBeInTheDocument();
  const row = () => screen.getByText("Jasmine rice").closest("li") as HTMLElement;
  fireEvent.click(within(row()).getByRole("checkbox", { name: "Got Jasmine rice" }));
  await waitFor(() => expect(within(row()).getByRole("checkbox")).toHaveAttribute("aria-checked", "true"));
  expect(fakes.store.boxes.get("2026-W49")!.lines.find((l) => l.name === "Jasmine rice")!.checked).toBe(true);
});

test("Order, the Plan picker, onboarding and the QR screen send the phone back to the Menu", async () => {
  for (const hash of ["#/order", "#/plan", "#/welcome", "#/settings", "#/phone"]) {
    const { unmount } = render(
      <AdaptersProvider value={createFakeAdapters()}>
        <App />
      </AdaptersProvider>,
    );
    location.hash = hash;
    window.dispatchEvent(new HashChangeEvent("hashchange"));
    await waitFor(() => expect(location.hash).toBe("#/menu"));
    unmount();
  }
});

// ticket #150: the Phone companion draws the same Step pictures (same screens as the computer).
test("recipe page and cook mode show the Step pictures on the phone too (#150)", async () => {
  renderPhone(`#/recipe/${ID}?week=2026-W49`);
  await screen.findByRole("heading", { level: 1, name: "Honey Garlic Chicken" });
  const steps = screen.getAllByRole("listitem").filter((li) => li.classList.contains("rx-step"));
  expect(steps).toHaveLength(6);
  for (const li of steps) expect(li.querySelector(".rx-step__picture")).not.toBeNull();

  location.hash = `#/cook/${ID}?week=2026-W49`;
  window.dispatchEvent(new HashChangeEvent("hashchange"));
  expect(await screen.findByText("Step 1 of 6")).toBeInTheDocument();
  expect(document.querySelector(".cook-step__head .cook-step__picture")).toHaveClass("step-picture--tool");
});
// end ticket #150
