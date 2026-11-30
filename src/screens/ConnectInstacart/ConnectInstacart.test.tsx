import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { ConnectInstacart } from "./ConnectInstacart";

afterEach(() => {
  location.hash = "";
});

test("Claude with the connector: full cart fill, saved on Next", async () => {
  const fakes = createFakeAdapters();
  fakes.store.settings = { ...fakes.store.settings, reach: { ...fakes.store.settings.reach!, checkedAt: "2026-11-30T12:00:00Z" } };
  render(
    <AdaptersProvider value={fakes}>
      <ConnectInstacart />
    </AdaptersProvider>,
  );
  expect(await screen.findByText("Claude Code can fill your Instacart cart.")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Next" }));
  await waitFor(() => expect(location.hash).toBe("#/store"));
  expect(fakes.store.settings.reach?.reach).toBe("full_cart_fill");
});

test("Claude without the connector: steps, open claude.ai, check again", async () => {
  const fakes = createFakeAdapters();
  let connected = false;
  const base = fakes.agent;
  fakes.agent = {
    ...base,
    checkInstacart: async (kind) =>
      connected
        ? { agent: kind, reach: "full_cart_fill", detail: "Claude Code lists the Instacart connector's tools.", setup: null, checkedAt: "2026-11-30T12:00:00Z" }
        : {
            agent: kind,
            reach: "list_only",
            detail: "Claude Code doesn't list an Instacart connector yet.",
            setup: { url: "https://claude.ai/settings/connectors", steps: ["Open Connectors", "Connect Instacart", "Come back"] },
            checkedAt: "2026-11-30T12:00:00Z",
          },
  };
  render(
    <AdaptersProvider value={fakes}>
      <ConnectInstacart />
    </AdaptersProvider>,
  );
  expect(await screen.findByRole("heading", { level: 1, name: "Add Instacart to Claude" })).toBeInTheDocument();
  expect(screen.getByText("Connect Instacart")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Continue with a shopping list" })).toBeEnabled();
  fireEvent.click(screen.getByRole("button", { name: /Open claude.ai connectors/ }));
  await waitFor(() => expect(fakes.store.opened).toContain("https://claude.ai/settings/connectors"));
  connected = true;
  fireEvent.click(screen.getByRole("button", { name: /Check again/ }));
  expect(await screen.findByText("Claude Code can fill your Instacart cart.")).toBeInTheDocument();
});

test("an AI without Instacart continues with a shopping list", async () => {
  const fakes = createFakeAdapters();
  fakes.store.settings = { ...fakes.store.settings, agent: "codex", reach: null };
  render(
    <AdaptersProvider value={fakes}>
      <ConnectInstacart />
    </AdaptersProvider>,
  );
  expect(await screen.findByText("Codex CLI can't reach Instacart from here.")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Continue with a shopping list" }));
  await waitFor(() => expect(location.hash).toBe("#/store"));
  expect(fakes.store.settings.reach?.reach).toBe("list_only");
});

test("no AI chosen yet goes back to choosing one", async () => {
  const fakes = createFakeAdapters();
  fakes.store.settings = { ...fakes.store.settings, agent: null };
  render(
    <AdaptersProvider value={fakes}>
      <ConnectInstacart />
    </AdaptersProvider>,
  );
  await waitFor(() => expect(location.hash).toBe("#/agent"));
});
