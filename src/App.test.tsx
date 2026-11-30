import { act, render, screen, waitFor, within } from "@testing-library/react";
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
