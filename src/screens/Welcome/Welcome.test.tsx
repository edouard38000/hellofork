import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { App } from "../../App";
import { Welcome } from "./Welcome";

afterEach(() => {
  location.hash = "";
});

test("says what HelloFork is and that it's free", () => {
  render(<Welcome />);
  expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(/meal kit/i);
  expect(screen.getByText("Free, no subscription")).toBeInTheDocument();
  expect(screen.getByRole("list", { name: "Sign-up steps" })).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Get started" }));
  expect(location.hash).toBe("#/agent");
});

test("a first-time user lands on Welcome", async () => {
  const fakes = createFakeAdapters();
  fakes.store.settings = { ...fakes.store.settings, onboarded: false };
  location.hash = "#/menu";
  render(
    <AdaptersProvider value={fakes}>
      <App />
    </AdaptersProvider>,
  );
  await waitFor(() => expect(location.hash).toBe("#/welcome"));
  expect(await screen.findByText("Free, no subscription")).toBeInTheDocument();
});

test("an onboarded user stays on the Menu", async () => {
  const fakes = createFakeAdapters();
  location.hash = "#/menu";
  render(
    <AdaptersProvider value={fakes}>
      <App />
    </AdaptersProvider>,
  );
  await new Promise((r) => setTimeout(r, 0));
  expect(location.hash).toBe("#/menu");
});
