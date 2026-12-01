import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { advanceJob } from "../../adapters/fixtures";
import { VideoImportScreen, activeRow, shortLink } from "./VideoImportScreen";

function renderScreen() {
  const fakes = createFakeAdapters();
  render(
    <AdaptersProvider value={fakes}>
      <VideoImportScreen />
    </AdaptersProvider>,
  );
  return fakes;
}

test("the steps follow the core's statuses", () => {
  expect(activeRow("queued")).toBe(-1);
  expect(activeRow("downloading")).toBe(0);
  expect(activeRow("reading")).toBe(1);
  expect(activeRow("writing")).toBe(2);
  expect(activeRow("done")).toBe(3);
  expect(shortLink("https://www.instagram.com/reel/abc/")).toBe("instagram.com/reel/abc/");
});

test("lists earlier imports: a done one opens its recipe, a no-recipe one says why", async () => {
  renderScreen();
  const list = await screen.findByRole("list", { name: "Imported videos" });
  const items = within(list).getAllByRole("listitem");
  expect(items.length).toBeGreaterThanOrEqual(2);
  expect(within(list).getByRole("link", { name: "Open" })).toHaveAttribute("href", expect.stringContaining("r_lemon_butter_salmon"));
  expect(within(list).getByText("The video shows a dance, not a dish.")).toBeInTheDocument();
});

test("a pasted link starts an import on this week, shows its steps, then links to the recipe", async () => {
  const fakes = renderScreen();
  const input = await screen.findByLabelText("Video link");
  await waitFor(() => expect(screen.getByLabelText("Week")).toHaveValue("2026-W49"));
  fireEvent.change(input, { target: { value: "https://www.tiktok.com/@cook/video/42" } });
  fireEvent.click(screen.getByRole("button", { name: "Import" }));

  await screen.findByRole("list", { name: "Progress" });
  const job = [...fakes.store.jobs.values()].find((j) => j.sourceUrl === "https://www.tiktok.com/@cook/video/42")!;
  expect(job.week).toBe("2026-W49");

  // Step 2 is titled for what it does (the core's label for it): picking frames, not reading the caption.
  advanceJob(fakes.store, job.id, { status: "reading", stepLabel: "Picking the key frames" });
  await waitFor(() => expect(screen.getByRole("listitem", { current: "step" })).toHaveTextContent("Picking the key frames"), { timeout: 3000 });
  expect(screen.getByRole("heading", { name: "Picking the key frames" })).toBeInTheDocument();
  expect(screen.getByRole("listitem", { current: "step" })).toHaveTextContent("Frames at every cut, the opening and the last shot");

  // The Imported videos row follows the live Job, like the panel.
  const row = within(screen.getByRole("list", { name: "Imported videos" }))
    .getAllByRole("listitem")
    .find((li) => li.textContent?.includes("tiktok.com/@cook/video/42"))!;
  expect(row).toHaveTextContent("Picking the key frames");
  expect(row).toHaveTextContent("Picking frames");

  advanceJob(fakes.store, job.id, { status: "done", stepLabel: "Lemon Butter Salmon is on your Menu", recipeId: "r_lemon_butter_salmon" });
  const open = await screen.findByRole("link", { name: "Open the recipe" }, { timeout: 3000 });
  expect(open).toHaveAttribute("href", expect.stringContaining("r_lemon_butter_salmon"));
  expect(screen.getByRole("heading", { name: "Recipe added" })).toBeInTheDocument();
});

test("a video with no recipe says so, and nothing is invented", async () => {
  const fakes = renderScreen();
  fireEvent.change(await screen.findByLabelText("Video link"), { target: { value: "https://www.instagram.com/reel/dance/" } });
  await waitFor(() => expect(screen.getByRole("button", { name: "Import" })).toBeEnabled());
  fireEvent.click(screen.getByRole("button", { name: "Import" }));
  await screen.findByRole("list", { name: "Progress" });
  const job = [...fakes.store.jobs.values()].find((j) => j.sourceUrl === "https://www.instagram.com/reel/dance/")!;
  advanceJob(fakes.store, job.id, { status: "no_recipe", stepLabel: "No recipe in this video", error: "Only a dance, no cooking" });
  expect(await screen.findByText(/Only a dance, no cooking\./, {}, { timeout: 3000 })).toBeInTheDocument();
  expect(screen.queryByRole("link", { name: "Open the recipe" })).not.toBeInTheDocument();
});

test("a failed import shows the reason and points at the cookies setting", async () => {
  const fakes = renderScreen();
  fireEvent.change(await screen.findByLabelText("Video link"), { target: { value: "https://www.instagram.com/reel/private/" } });
  await waitFor(() => expect(screen.getByRole("button", { name: "Import" })).toBeEnabled());
  fireEvent.click(screen.getByRole("button", { name: "Import" }));
  await screen.findByRole("list", { name: "Progress" });
  const job = [...fakes.store.jobs.values()].find((j) => j.sourceUrl === "https://www.instagram.com/reel/private/")!;
  advanceJob(fakes.store, job.id, { status: "failed", stepLabel: "Couldn't import this video", error: "yt-dlp: login required" });
  const alert = await screen.findByRole("alert", {}, { timeout: 3000 });
  expect(alert).toHaveTextContent("yt-dlp: login required.");
  expect(within(alert).getByRole("link", { name: "Settings" })).toHaveAttribute("href", "#/settings");
});

test("a refused link shows the core's message alone, without an error-state prefix", async () => {
  renderScreen();
  fireEvent.change(await screen.findByLabelText("Video link"), { target: { value: "ftp://example.com/clip" } });
  await waitFor(() => expect(screen.getByRole("button", { name: "Import" })).toBeEnabled());
  fireEvent.click(screen.getByRole("button", { name: "Import" }));
  const alert = await screen.findByRole("alert");
  expect(alert).toHaveTextContent(/^Paste a link to a video\.$/);
  expect(screen.queryByText(/Something went wrong/)).not.toBeInTheDocument();
});

test("in Demo mode it says a real AI is needed, links to Choose your AI and keeps the form off (#94)", async () => {
  const fakes = createFakeAdapters();
  fakes.store.settings = { ...fakes.store.settings, agent: "demo", reach: null };
  render(
    <AdaptersProvider value={fakes}>
      <VideoImportScreen />
    </AdaptersProvider>,
  );
  expect(await screen.findByText(/Video import needs a real AI/)).toBeInTheDocument();
  expect(screen.getByRole("link", { name: "Choose an AI" })).toHaveAttribute("href", "#/agent");
  expect(screen.getByLabelText("Video link")).toBeDisabled();
  expect(screen.getByRole("button", { name: "Import" })).toBeDisabled();
});
