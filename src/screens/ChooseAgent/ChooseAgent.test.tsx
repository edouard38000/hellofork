import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { AgentStatus } from "../../contract";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { ChooseAgent } from "./ChooseAgent";

afterEach(() => {
  location.hash = "";
});

function setup() {
  const fakes = createFakeAdapters();
  render(
    <AdaptersProvider value={fakes}>
      <ChooseAgent />
    </AdaptersProvider>,
  );
  return fakes;
}

test("lists the three AIs with what detection found, and saves the pick", async () => {
  const fakes = setup();
  const group = screen.getByRole("radiogroup", { name: "Your AI" });
  expect(await within(group).findByText("Ready")).toBeInTheDocument();
  expect(within(group).getAllByText("Not installed")).toHaveLength(2);
  expect(screen.getByRole("radio", { name: /Claude Code/ })).toBeChecked();
  expect(screen.getByText(/installed and signed in/)).toBeInTheDocument();

  fireEvent.click(screen.getByRole("button", { name: "Next" }));
  await waitFor(() => expect(location.hash).toBe("#/instacart"));
  expect(fakes.store.settings.agent).toBe("claude");
});

test("an AI that isn't installed offers its official install, and Next waits", async () => {
  setup();
  await screen.findByText("Ready");
  fireEvent.click(screen.getByRole("radio", { name: /Codex CLI/ }));
  expect(screen.getByRole("heading", { name: "Codex CLI isn't installed yet" })).toBeInTheDocument();
  expect(screen.getByText("install codex")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Next" })).toBeDisabled();
  fireEvent.click(screen.getByRole("button", { name: "Install Codex CLI" }));
  expect(await screen.findByText(/Installing Codex CLI in a terminal window/)).toBeInTheDocument();
});

test("a signed-out AI offers its own sign-in, then Check again", async () => {
  const fakes = createFakeAdapters();
  let signedIn = false;
  const claude = (): AgentStatus => ({
    kind: "claude",
    label: "Claude Code",
    installed: true,
    version: "2.4.0",
    path: "/usr/local/bin/claude",
    signedIn,
    installCommand: "install claude",
    installUrl: "https://example.com/claude",
    signInCommand: "claude",
    signInUrl: null,
  });
  const base = fakes.agent;
  fakes.agent = {
    ...base,
    detect: async (k) => (k === "claude" ? claude() : base.detect(k)),
  };
  render(
    <AdaptersProvider value={fakes}>
      <ChooseAgent />
    </AdaptersProvider>,
  );
  expect(await screen.findByRole("heading", { name: "Sign in to Claude Code" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Next" })).toBeDisabled();
  fireEvent.click(screen.getByRole("button", { name: "Sign in to Claude Code" }));
  expect(await screen.findByText(/Finish signing in/)).toBeInTheDocument();
  signedIn = true;
  fireEvent.click(screen.getByRole("button", { name: /Check again/ }));
  await waitFor(() => expect(screen.getByRole("button", { name: "Next" })).toBeEnabled());
});

test("switching AI clears the old Instacart reach", async () => {
  const fakes = createFakeAdapters();
  const base = fakes.agent;
  fakes.agent = { ...base, detect: async (k) => ({ ...(await base.detect(k)), installed: true, signedIn: true }) };
  render(
    <AdaptersProvider value={fakes}>
      <ChooseAgent />
    </AdaptersProvider>,
  );
  await waitFor(() => expect(screen.getAllByText("Ready")).toHaveLength(3));
  fireEvent.click(screen.getByRole("radio", { name: /Gemini CLI/ }));
  fireEvent.click(screen.getByRole("button", { name: "Next" }));
  await waitFor(() => expect(location.hash).toBe("#/instacart"));
  expect(fakes.store.settings.agent).toBe("gemini");
  expect(fakes.store.settings.reach).toBeNull();
});

test("one slow AI doesn't hold up the others", async () => {
  const fakes = createFakeAdapters();
  const base = fakes.agent;
  fakes.agent = { ...base, detect: (k) => (k === "gemini" ? new Promise(() => undefined) : base.detect(k)) };
  render(
    <AdaptersProvider value={fakes}>
      <ChooseAgent />
    </AdaptersProvider>,
  );
  await waitFor(() => expect(screen.getByRole("button", { name: "Next" })).toBeEnabled());
  expect(screen.getByRole("radio", { name: /Claude Code/ })).toBeChecked();
});
