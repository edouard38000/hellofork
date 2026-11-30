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
  expect(screen.getByRole("heading", { level: 1, name: "Menu" })).toBeInTheDocument();
});

test("has a placeholder route for every screen in the contract", () => {
  render(<App />);
  const list = within(screen.getByRole("navigation", { name: "All screens" }));
  for (const s of SCREENS) expect(list.getByRole("link", { name: new RegExp(`^${s.title}`) })).toBeInTheDocument();
});

test("follows the hash to a screen", async () => {
  location.hash = "#/box?week=2026-W49";
  render(<App />);
  expect(await screen.findByRole("heading", { level: 1, name: "Your box" })).toBeInTheDocument();
  expect(screen.getByText("Coming in ticket #7")).toBeInTheDocument();
});
