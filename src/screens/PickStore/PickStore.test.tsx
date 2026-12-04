import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { Store, StoreListing } from "../../contract";

const costco: Store = { id: "costco", name: "Costco", logoUrl: null, source: "instacart" };
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { PickStore, matchStore, typedStore } from "./PickStore";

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
  // The Store already saved is kept until another is picked; a new ZIP code asks for stores again.
  expect(screen.getByRole("note")).toHaveTextContent("Your store: Safeway");
  expect(screen.getByRole("button", { name: "Finish" })).toBeEnabled();
  fireEvent.change(zip, { target: { value: "10001" } });
  expect(screen.getByRole("button", { name: "Finish" })).toBeDisabled();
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
  expect(screen.getByText("Instacart search links will use the store name you type here.")).toBeInTheDocument();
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
  expect(await screen.findByText("We couldn't find Kroger on Instacart")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Keep it anyway" }));
  await waitFor(() => expect(location.hash).toBe("#/settings"));
  expect(fakes.store.settings.store).toEqual({ id: "kroger", name: "Kroger", logoUrl: null, source: "typed" });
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

function renderWith(fakes: ReturnType<typeof createFakeAdapters>) {
  render(
    <AdaptersProvider value={fakes}>
      <PickStore />
    </AdaptersProvider>,
  );
}

for (const mode of ["onboarding", "settings"] as const) {
  const finishLabel = mode === "onboarding" ? "Finish" : "Save";
  const home = mode === "onboarding" ? "#/plan" : "#/settings";
  function fakesFor() {
    const fakes = createFakeAdapters();
    if (mode === "onboarding") fakes.store.settings = { ...fakes.store.settings, onboarded: false, postalCode: null, store: null };
    return fakes;
  }

  test(`${mode}: no store at the ZIP says so, offers another ZIP or a typed name, and Finish waits`, async () => {
    const fakes = fakesFor();
    const listStores = vi.fn(async () => ({ stores: [], addressPostalCode: null }));
    fakes.agent.listStores = listStores;
    renderWith(fakes);
    const zip = await screen.findByLabelText("ZIP code");
    fireEvent.change(zip, { target: { value: "99950" } });
    fireEvent.click(screen.getByRole("button", { name: /Find stores/ }));
    expect(await screen.findByText("No stores found near 99950")).toBeInTheDocument();
    expect(listStores).toHaveBeenCalledWith("claude", "99950");
    expect(screen.getByRole("button", { name: finishLabel })).toBeDisabled();

    fireEvent.click(screen.getByRole("button", { name: "Try another ZIP" }));
    expect(zip).toHaveValue("");
    expect(zip).toHaveFocus();
    expect(screen.queryByText(/No stores found/)).not.toBeInTheDocument();

    fireEvent.change(zip, { target: { value: "99950" } });
    fireEvent.click(screen.getByRole("button", { name: /Find stores/ }));
    await screen.findByText("No stores found near 99950");
    fireEvent.click(screen.getByRole("button", { name: "Type your store's name instead" }));
    expect(screen.getByLabelText("Your store")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: finishLabel })).toBeDisabled();
  });

  test(`${mode}: a typed name the Agent finds is saved as the Instacart store`, async () => {
    const fakes = fakesFor();
    const listStores = vi.fn(async () => ({ stores: [costco], addressPostalCode: "10001" }));
    fakes.agent.listStores = listStores;
    renderWith(fakes);
    const zip = await screen.findByLabelText("ZIP code");
    fireEvent.change(zip, { target: { value: "10001" } });
    fireEvent.click(screen.getByRole("button", { name: "Type your store's name instead" }));
    fireEvent.change(screen.getByLabelText("Your store"), { target: { value: "costco wholesale" } });
    fireEvent.click(screen.getByRole("button", { name: finishLabel }));
    await waitFor(() => expect(location.hash).toBe(home));
    expect(listStores).toHaveBeenCalledWith("claude", "10001");
    expect(fakes.store.settings.store).toEqual({ id: "costco", name: "Costco", logoUrl: null, source: "instacart" });
    expect(fakes.store.settings.postalCode).toBe("10001");
  });

  test(`${mode}: a typed name the Agent can't find offers Keep it anyway or Change`, async () => {
    const fakes = fakesFor();
    fakes.agent.listStores = vi.fn(async () => ({ stores: [costco], addressPostalCode: "10001" }));
    renderWith(fakes);
    const zip = await screen.findByLabelText("ZIP code");
    fireEvent.change(zip, { target: { value: "10001" } });
    fireEvent.click(screen.getByRole("button", { name: "Type your store's name instead" }));
    const name = screen.getByLabelText("Your store");
    fireEvent.change(name, { target: { value: "Corner Market" } });
    fireEvent.click(screen.getByRole("button", { name: finishLabel }));
    expect(await screen.findByText("We couldn't find Corner Market on Instacart")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: finishLabel })).toBeDisabled();

    fireEvent.click(screen.getByRole("button", { name: "Change" }));
    expect(name).toHaveFocus();
    expect(screen.queryByText(/We couldn't find/)).not.toBeInTheDocument();

    fireEvent.change(name, { target: { value: "Corner Mart" } });
    fireEvent.click(screen.getByRole("button", { name: finishLabel }));
    await screen.findByText("We couldn't find Corner Mart on Instacart");
    fireEvent.click(screen.getByRole("button", { name: "Keep it anyway" }));
    await waitFor(() => expect(location.hash).toBe(home));
    expect(fakes.store.settings.store).toEqual({ id: "corner-mart", name: "Corner Mart", logoUrl: null, source: "typed" });
  });

  test(`${mode}: a ZIP code that isn't 5 digits never reaches the Agent`, async () => {
    const fakes = fakesFor();
    const listStores = vi.fn(async () => ({ stores: [], addressPostalCode: null }));
    fakes.agent.listStores = listStores;
    renderWith(fakes);
    const zip = await screen.findByLabelText("ZIP code");
    fireEvent.change(zip, { target: { value: "941" } });
    expect(screen.getByText("A ZIP code has 5 digits.")).toBeInTheDocument();
    const find = screen.getByRole("button", { name: /Find stores/ });
    expect(find).toBeDisabled();
    fireEvent.click(find);
    fireEvent.keyDown(zip, { key: "Enter" });
    // A typed name can't be checked either.
    fireEvent.click(screen.getByRole("button", { name: "Type your store's name instead" }));
    fireEvent.change(screen.getByLabelText("Your store"), { target: { value: "Costco" } });
    expect(screen.getByRole("button", { name: finishLabel })).toBeDisabled();
    fireEvent.click(screen.getByRole("button", { name: finishLabel }));
    expect(listStores).not.toHaveBeenCalled();
  });
}

test("typed names match listed stores loosely", () => {
  const list = [
    { id: "lowes-foods", name: "Lowes Foods", logoUrl: null, source: "instacart" as const },
    { id: "le-marche-cezanne", name: "Le Marché Cezanne", logoUrl: null, source: "instacart" as const },
    { id: "costco", name: "Costco", logoUrl: null, source: "instacart" as const },
  ];
  expect(matchStore("le marche cezanne", list)?.id).toBe("le-marche-cezanne");
  expect(matchStore("Lowe's Foods", list)?.id).toBe("lowes-foods");
  expect(matchStore("Costco Wholesale", list)?.id).toBe("costco");
  expect(matchStore("co", list)).toBeNull();
  expect(matchStore("Kroger", list)).toBeNull();
  expect(matchStore("  ", list)).toBeNull();
});

test("stores the Agent lists for a ZIP code changed meanwhile are dropped", async () => {
  const fakes = createFakeAdapters();
  let answer: (listing: StoreListing) => void = () => {};
  fakes.agent.listStores = () => new Promise<StoreListing>((resolve) => (answer = resolve));
  render(
    <AdaptersProvider value={fakes}>
      <PickStore />
    </AdaptersProvider>,
  );
  const zip = await screen.findByDisplayValue("94110");
  fireEvent.click(screen.getByRole("button", { name: /Find stores/ }));
  fireEvent.change(zip, { target: { value: "10001" } });
  await act(async () => answer({ stores: [costco], addressPostalCode: "94110" }));
  expect(screen.queryByRole("radio", { name: /Costco/ })).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();
});

test("while a typed name is checked, the spinner names the store asked, even if the field changes", async () => {
  const fakes = createFakeAdapters();
  let answer: (listing: StoreListing) => void = () => {};
  fakes.agent.listStores = () => new Promise<StoreListing>((resolve) => (answer = resolve));
  render(
    <AdaptersProvider value={fakes}>
      <PickStore />
    </AdaptersProvider>,
  );
  await screen.findByDisplayValue("94110");
  fireEvent.click(screen.getByRole("button", { name: "Type your store's name instead" }));
  const name = screen.getByLabelText("Your store");
  fireEvent.change(name, { target: { value: "  Costco " } });
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  expect(await screen.findByText("Looking for Costco on Instacart near 94110…")).toBeInTheDocument();
  fireEvent.change(name, { target: { value: "" } });
  expect(screen.getByText("Looking for Costco on Instacart near 94110…")).toBeInTheDocument();
  await act(async () => answer({ stores: [costco], addressPostalCode: "94110" }));
  expect(screen.queryByText(/Looking for/)).not.toBeInTheDocument();
});

for (const [label, addressPostalCode, line] of [
  ["in the ZIP code typed", "10001", null],
  ["in another ZIP code", "94110", "These stores deliver to your Instacart address (ZIP 94110), not 10001. Change your default address in Instacart, or type your store's name."],
  ["unknown", null, "These stores deliver to your Instacart default address."],
] as const) {
  test(`the Instacart address ${label}: the stores show, with the line that fits`, async () => {
    const fakes = createFakeAdapters();
    fakes.agent.listStores = vi.fn(async () => ({ stores: [costco], addressPostalCode }));
    render(
      <AdaptersProvider value={fakes}>
        <PickStore />
      </AdaptersProvider>,
    );
    const zip = await screen.findByLabelText("ZIP code");
    fireEvent.change(zip, { target: { value: "10001" } });
    fireEvent.click(screen.getByRole("button", { name: /Find stores/ }));
    expect(await screen.findByRole("radio", { name: /Costco/ })).toBeChecked();
    expect(screen.queryByText(/No stores found/)).not.toBeInTheDocument();
    if (line) expect(screen.getByText(line)).toBeInTheDocument();
    else expect(screen.queryByText(/These stores deliver/)).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Save" })).toBeEnabled();
  });
}

test("the Store survives switching to Demo and back (#114)", async () => {
  const fakes = createFakeAdapters();
  const safeway = fakes.store.settings.store!;
  const fullReach = fakes.store.settings.reach!;
  expect(safeway.source).toBe("instacart");

  // Choose Demo (the Agent step clears the reach), then Demo's Instacart step saves its list-only reach.
  await fakes.settings.update({ agent: "demo", reach: null });
  await fakes.settings.update({ reach: await fakes.agent.checkInstacart("demo") });
  const demo = render(
    <AdaptersProvider value={fakes}>
      <PickStore />
    </AdaptersProvider>,
  );
  expect(await screen.findByDisplayValue("Safeway")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(location.hash).toBe("#/settings"));
  expect(fakes.store.settings.store).toEqual(safeway);
  demo.unmount();

  // Back to Claude Code with its full cart fill: the Instacart Store is still the one picked.
  location.hash = "";
  await fakes.settings.update({ agent: "claude", reach: null });
  await fakes.settings.update({ reach: fullReach });
  render(
    <AdaptersProvider value={fakes}>
      <PickStore />
    </AdaptersProvider>,
  );
  await waitFor(() => expect(screen.getByRole("note")).toHaveTextContent("Your store: Safeway"));
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(location.hash).toBe("#/settings"));
  expect(fakes.store.settings.store).toEqual(safeway);
});

test("a Store logo that doesn't load shows the Store's first letter (ticket #140)", async () => {
  const fakes = createFakeAdapters();
  const logo = "http://example.com/safeway.png";
  fakes.store.settings = {
    ...fakes.store.settings,
    onboarded: false,
    store: { id: "safeway", name: "Safeway", logoUrl: logo, source: "instacart" },
  };
  const { container } = render(
    <AdaptersProvider value={fakes}>
      <PickStore />
    </AdaptersProvider>,
  );
  await waitFor(() => expect(screen.getByRole("button", { name: /Find stores/ })).toBeInTheDocument());
  fireEvent.click(screen.getByRole("button", { name: /Find stores/ }));
  const safeway = await screen.findByRole("radio", { name: /Safeway/ });
  const img = container.querySelector(`img[src="${logo}"]`);
  expect(img).not.toBeNull();
  fireEvent.error(img!);
  await waitFor(() => expect(container.querySelector(`img[src="${logo}"]`)).toBeNull());
  expect([...container.querySelectorAll("span[aria-hidden]")].some((e) => e.textContent === "S")).toBe(true);
  expect(safeway).toBeInTheDocument();
});
