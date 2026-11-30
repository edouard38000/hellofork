import { render, screen, within } from "@testing-library/react";
import { App } from "./App";
import { SCREENS } from "./contract";
import { AdaptersProvider } from "./adapters";
import { createFakeAdapters } from "./adapters/fake";

afterEach(() => {
  location.hash = "";
});

test("renders the shell with the wordmark and the Menu by default", () => {
  render(<App />);
  expect(screen.getByRole("main")).toBeInTheDocument();
  expect(screen.getByRole("link", { name: "HelloFork home" })).toBeInTheDocument();
  expect(within(screen.getByRole("navigation", { name: "Main" })).getByRole("link", { name: "Menu" })).toHaveAttribute("aria-current", "page");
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
