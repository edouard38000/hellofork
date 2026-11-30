import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { PickStore, typedStore } from "./PickStore";

afterEach(() => {
  location.hash = "";
});

test("with Instacart reach: ZIP code, the Agent's stores, pick one, finish onboarding", async () => {
  const fakes = createFakeAdapters();
  fakes.store.settings = { ...fakes.store.settings, onboarded: false, postalCode: null };
  render(
    <AdaptersProvider value={fakes}>
      <PickStore />
    </AdaptersProvider>,
  );
  const zip = await screen.findByLabelText("ZIP code");
  await waitFor(() => expect(screen.getByRole("button", { name: /Find stores/ })).toBeInTheDocument());
  expect(screen.getByRole("button", { name: "Finish" })).toBeDisabled();
  fireEvent.change(zip, { target: { value: "10001" } });
  fireEvent.click(screen.getByRole("button", { name: /Find stores/ }));
  expect(await screen.findByRole("radio", { name: /Costco/ })).toBeInTheDocument();
  expect(screen.getByRole("radio", { name: /Safeway/ })).toBeChecked();
  fireEvent.click(screen.getByRole("radio", { name: /Costco/ }));
  fireEvent.click(screen.getByRole("button", { name: "Finish" }));
  await waitFor(() => expect(location.hash).toBe("#/plan"));
  expect(fakes.store.settings.store).toEqual({ id: "costco", name: "Costco", logoUrl: null, source: "instacart" });
  expect(fakes.store.settings.postalCode).toBe("10001");
  expect(fakes.store.settings.onboarded).toBe(true);
});

test("without reach: type the Store's name", async () => {
  const fakes = createFakeAdapters();
  fakes.store.settings = { ...fakes.store.settings, agent: "codex", reach: null, store: null, onboarded: false };
  render(
    <AdaptersProvider value={fakes}>
      <PickStore />
    </AdaptersProvider>,
  );
  const name = await screen.findByLabelText("Your store");
  expect(screen.queryByRole("button", { name: /Find stores/ })).not.toBeInTheDocument();
  fireEvent.change(name, { target: { value: "Trader Joe's" } });
  fireEvent.click(screen.getByRole("button", { name: "Finish" }));
  await waitFor(() => expect(location.hash).toBe("#/plan"));
  expect(fakes.store.settings.store).toEqual({ id: "trader-joe-s", name: "Trader Joe's", logoUrl: null, source: "typed" });
});

test("from Settings, saving goes back to Settings", async () => {
  const fakes = createFakeAdapters();
  render(
    <AdaptersProvider value={fakes}>
      <PickStore />
    </AdaptersProvider>,
  );
  await screen.findByDisplayValue("94110");
  fireEvent.click(screen.getByRole("button", { name: "Type your store's name instead" }));
  fireEvent.change(screen.getByLabelText("Your store"), { target: { value: "Kroger" } });
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(location.hash).toBe("#/settings"));
  expect(fakes.store.settings.store?.name).toBe("Kroger");
});

test("typed Store ids are slugs", () => {
  expect(typedStore("  Sprouts Farmers Market ").id).toBe("sprouts-farmers-market");
});

test("changing the ZIP code drops stores listed for the old one", async () => {
  const fakes = createFakeAdapters();
  render(
    <AdaptersProvider value={fakes}>
      <PickStore />
    </AdaptersProvider>,
  );
  const zip = await screen.findByDisplayValue("94110");
  fireEvent.click(screen.getByRole("button", { name: /Find stores/ }));
  expect(await screen.findByRole("radio", { name: /Costco/ })).toBeInTheDocument();
  fireEvent.change(zip, { target: { value: "10001" } });
  expect(screen.queryByRole("radio", { name: /Costco/ })).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();
});
