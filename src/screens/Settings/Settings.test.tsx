import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { Settings } from "./Settings";

test("shows the Agent, its Instacart reach and the Store, with links to change them", async () => {
  const fakes = createFakeAdapters();
  render(
    <AdaptersProvider value={fakes}>
      <Settings />
    </AdaptersProvider>,
  );
  const ai = await screen.findByRole("region", { name: "Your Agent" });
  expect(within(ai).getByText("Claude Code")).toBeInTheDocument();
  expect(within(ai).getByText("Full cart fill")).toBeInTheDocument();
  expect(within(ai).getByRole("link", { name: "Change Agent" })).toHaveAttribute("href", "#/agent");
  expect(within(ai).getByRole("link", { name: "Check again" })).toHaveAttribute("href", "#/instacart");
  const store = screen.getByRole("region", { name: "Your store" });
  expect(within(store).getByText("Safeway")).toBeInTheDocument();
  expect(within(store).getByText(/ZIP 94110/)).toBeInTheDocument();
  expect(within(store).getByRole("link", { name: "Change store" })).toHaveAttribute("href", "#/store");
});

test("edits the Pantry staples: add, remove and reset to defaults, saved through settings.update", async () => {
  const fakes = createFakeAdapters();
  // The defaults come from the core (Settings.defaultStaples), not from the screen.
  const defaults = ["salt", "cumin"];
  fakes.store.settings = { ...fakes.store.settings, defaultStaples: defaults };
  render(
    <AdaptersProvider value={fakes}>
      <Settings />
    </AdaptersProvider>,
  );
  const section = within(await screen.findByRole("region", { name: "Pantry staples" }));
  const chips = () => section.getAllByRole("listitem").map((li) => li.textContent);
  expect(chips()).toEqual(fakes.store.settings.staples);

  fireEvent.change(section.getByLabelText("Add a Pantry staple"), { target: { value: "  soy sauce " } });
  fireEvent.click(section.getByRole("button", { name: "Add" }));
  await waitFor(() => expect(fakes.store.settings.staples).toContain("soy sauce"));
  await waitFor(() => expect(chips()).toContain("soy sauce"));
  expect(section.getByLabelText("Add a Pantry staple")).toHaveValue("");

  // The same name twice is not added again.
  fireEvent.change(section.getByLabelText("Add a Pantry staple"), { target: { value: "Salt" } });
  fireEvent.click(section.getByRole("button", { name: "Add" }));
  await waitFor(() => expect(section.getByLabelText("Add a Pantry staple")).toHaveValue(""));
  expect(fakes.store.settings.staples.filter((s) => s.toLowerCase() === "salt")).toHaveLength(1);

  fireEvent.click(section.getByRole("button", { name: "Remove red pepper flakes" }));
  await waitFor(() => expect(fakes.store.settings.staples).not.toContain("red pepper flakes"));
  await waitFor(() => expect(chips()).not.toContain("red pepper flakes"));

  fireEvent.click(section.getByRole("button", { name: "Reset to defaults" }));
  await waitFor(() => expect(fakes.store.settings.staples).toEqual(defaults));
  await waitFor(() => expect(chips()).toEqual(defaults));
  expect(section.getByRole("button", { name: "Reset to defaults" })).toBeDisabled();
  // The Box is built by the core from the saved list; the next settings.get (the Box opening) sees it.
  expect((await fakes.settings.get()).staples).toEqual(defaults);
});

test("says Agent, never AI, in Demo mode too (#114)", async () => {
  const fakes = createFakeAdapters();
  fakes.store.settings = { ...fakes.store.settings, agent: "demo" };
  render(
    <AdaptersProvider value={fakes}>
      <Settings />
    </AdaptersProvider>,
  );
  const agent = await screen.findByRole("region", { name: "Your Agent" });
  expect(within(agent).getByText("Demo mode")).toBeInTheDocument();
  expect(within(agent).getByText(/Switch to a real Agent any time/)).toBeInTheDocument();
  expect(within(agent).getByRole("link", { name: "Switch to a real Agent" })).toHaveAttribute("href", "#/agent");
  expect(within(agent).queryByText(/\bAI\b/)).not.toBeInTheDocument();
});
