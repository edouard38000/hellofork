import { render, screen, within } from "@testing-library/react";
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
  const ai = await screen.findByRole("region", { name: "Your AI" });
  expect(within(ai).getByText("Claude Code")).toBeInTheDocument();
  expect(within(ai).getByText("Full cart fill")).toBeInTheDocument();
  expect(within(ai).getByRole("link", { name: "Change AI" })).toHaveAttribute("href", "#/agent");
  expect(within(ai).getByRole("link", { name: "Check again" })).toHaveAttribute("href", "#/instacart");
  const store = screen.getByRole("region", { name: "Your store" });
  expect(within(store).getByText("Safeway")).toBeInTheDocument();
  expect(within(store).getByText(/ZIP 94110/)).toBeInTheDocument();
  expect(within(store).getByRole("link", { name: "Change store" })).toHaveAttribute("href", "#/store");
});
