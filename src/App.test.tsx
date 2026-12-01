import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { App } from "./App";
import { SCREENS } from "./contract";
import { AdaptersProvider } from "./adapters";
import { createFakeAdapters } from "./adapters/fake";

afterEach(() => {
  location.hash = "";
});

test("renders the shell with the wordmark and the Menu by default", async () => {
  render(<App />);
  expect(screen.getByRole("main")).toBeInTheDocument();
  expect(screen.getByRole("link", { name: "HelloFork home" })).toBeInTheDocument();
  expect(await within(screen.getByRole("navigation", { name: "Main" })).findByRole("link", { name: "Menu" })).toHaveAttribute("aria-current", "page");
});

test("the top nav offers only Settings until onboarding is finished", async () => {
  const fakes = createFakeAdapters();
  fakes.store.settings = { ...fakes.store.settings, onboarded: false };
  location.hash = "#/welcome";
  render(
    <AdaptersProvider value={fakes}>
      <App />
    </AdaptersProvider>,
  );
  const nav = within(screen.getByRole("navigation", { name: "Main" }));
  await waitFor(() => expect(nav.getAllByRole("link").map((a) => a.getAttribute("href"))).toEqual(["#/settings"]));
  expect(nav.queryByRole("link", { name: "Menu" })).not.toBeInTheDocument();

  // Finishing onboarding (the Store step saves onboarded and moves on) brings the other screens back.
  await act(async () => {
    await fakes.settings.update({ onboarded: true });
    location.hash = "#/plan";
  });
  expect(await nav.findByRole("link", { name: "Menu" })).toBeInTheDocument();
  expect(nav.getByRole("link", { name: "Settings" })).toBeInTheDocument();
});

test("every screen in the contract has its real screen (no placeholder left)", () => {
  for (const s of SCREENS) {
    location.hash = s.id === "recipe" || s.id === "cook" ? `#/${s.id}/r_sample` : `#/${s.id}`;
    const { unmount } = render(
      <AdaptersProvider value={createFakeAdapters()}>
        <App />
      </AdaptersProvider>,
    );
    expect(screen.queryByText(/^Coming in ticket/)).not.toBeInTheDocument();
    unmount();
  }
});

test("follows the hash to a screen", async () => {
  location.hash = "#/past-weeks";
  render(<App />);
  expect(await screen.findByRole("heading", { level: 1, name: "Past weeks" })).toBeInTheDocument();
  expect(screen.queryByText("Coming in ticket #11")).not.toBeInTheDocument();
});

test("Choose your AI offers Demo below the three AIs, and the header shows a Demo badge once it's picked (#94)", async () => {
  const fakes = createFakeAdapters();
  fakes.store.settings = { ...fakes.store.settings, onboarded: false, agent: null, reach: null };
  location.hash = "#/agent";
  render(
    <AdaptersProvider value={fakes}>
      <App />
    </AdaptersProvider>,
  );
  const group = screen.getByRole("radiogroup", { name: "Your AI" });
  await within(group).findByText("Ready");
  const names = within(group)
    .getAllByRole("radio")
    .map((r) => r.closest("label")?.textContent ?? "");
  expect(names).toHaveLength(4);
  expect(names[3]).toMatch(/Try it without an Agent/);
  expect(screen.queryByRole("link", { name: "Demo" })).not.toBeInTheDocument();

  fireEvent.click(screen.getByRole("radio", { name: /Try it without an Agent/ }));
  expect(screen.getByText(/Demo mode needs no AI/)).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Next" }));
  await waitFor(() => expect(location.hash).toBe("#/instacart"));
  expect(fakes.store.settings.agent).toBe("demo");
  const badge = await screen.findByRole("link", { name: "Demo" });
  expect(badge).toHaveAttribute("href", "#/settings");
  expect(await screen.findByText(/No Instacart in Demo mode/)).toBeInTheDocument();
});

test("Settings switches from Demo to a real AI and keeps the Plan and Pantry (#94)", async () => {
  const fakes = createFakeAdapters();
  fakes.store.settings = { ...fakes.store.settings, agent: "demo", reach: null, staples: ["salt", "rice"] };
  const plan = fakes.store.plan;
  location.hash = "#/settings";
  render(
    <AdaptersProvider value={fakes}>
      <App />
    </AdaptersProvider>,
  );
  expect(await screen.findByText("Demo mode")).toBeInTheDocument();
  expect(await screen.findByRole("link", { name: "Demo" })).toBeInTheDocument();
  const swap = screen.getByRole("link", { name: "Switch to a real Agent" });
  expect(swap).toHaveAttribute("href", "#/agent");
  act(() => {
    location.hash = "#/agent";
  });
  fireEvent.click(await screen.findByRole("radio", { name: /Claude Code/ }));
  await waitFor(() => expect(screen.getByRole("button", { name: "Next" })).toBeEnabled());
  fireEvent.click(screen.getByRole("button", { name: "Next" }));
  await waitFor(() => expect(location.hash).toBe("#/instacart"));
  expect(fakes.store.settings.agent).toBe("claude");
  expect(fakes.store.settings.staples).toEqual(["salt", "rice"]);
  expect(fakes.store.plan).toBe(plan);
  await waitFor(() => expect(screen.queryByRole("link", { name: "Demo" })).not.toBeInTheDocument());
});
