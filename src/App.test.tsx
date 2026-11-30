import { render, screen, within } from "@testing-library/react";
import { App } from "./App";
import { SCREENS } from "./contract";

afterEach(() => {
  location.hash = "";
});

test("renders the shell with the wordmark and the Menu by default", () => {
  render(<App />);
  expect(screen.getByRole("main")).toBeInTheDocument();
  expect(screen.getByRole("link", { name: "HelloFork home" })).toBeInTheDocument();
  expect(within(screen.getByRole("navigation", { name: "Main" })).getByRole("link", { name: "Menu" })).toHaveAttribute("aria-current", "page");
});

test("has a placeholder route for every screen in the contract", () => {
  location.hash = "#/phone";
  render(<App />);
  const list = within(screen.getByRole("navigation", { name: "All screens" }));
  for (const s of SCREENS) expect(list.getByRole("link", { name: new RegExp(`^${s.title}`) })).toBeInTheDocument();
});

test("follows the hash to a screen", async () => {
  location.hash = "#/past-weeks";
  render(<App />);
  expect(await screen.findByRole("heading", { level: 1, name: "Past weeks" })).toBeInTheDocument();
  expect(screen.queryByText("Coming in ticket #11")).not.toBeInTheDocument();
});
