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
  await waitFor(() => expect(screen.getByRole("listitem", { current: "step" })).toHaveTextContent("Picking the key frames"));
  expect(screen.getByRole("heading", { name: "Picking the key frames" })).toBeInTheDocument();
  expect(screen.getByRole("listitem", { current: "step" })).toHaveTextContent("Frames at every cut, the opening and the last shot");

  // The Imported videos row follows the live Job, like the panel.
  const row = within(screen.getByRole("list", { name: "Imported videos" }))
    .getAllByRole("listitem")
    .find((li) => li.textContent?.includes("tiktok.com/@cook/video/42"))!;
  expect(row).toHaveTextContent("Picking the key frames");
  expect(row).toHaveTextContent("Picking frames");

  advanceJob(fakes.store, job.id, { status: "done", stepLabel: "Lemon Butter Salmon is on your Menu", recipeId: "r_lemon_butter_salmon" });
  const open = await screen.findByRole("link", { name: "Open the recipe" });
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
  expect(await screen.findByText(/Only a dance, no cooking\./)).toBeInTheDocument();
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
  const alert = await screen.findByRole("alert");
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

/** Imports a link on this week (2026-W49) and ends the job done with `recipeId`. */
async function importDone(fakes: ReturnType<typeof createFakeAdapters>, recipeId: string, title: string) {
  fireEvent.change(await screen.findByLabelText("Video link"), { target: { value: "https://www.youtube.com/shorts/fajita" } });
  await waitFor(() => expect(screen.getByRole("button", { name: "Import" })).toBeEnabled());
  fireEvent.click(screen.getByRole("button", { name: "Import" }));
  await screen.findByRole("list", { name: "Progress" });
  const job = [...fakes.store.jobs.values()].find((j) => j.sourceUrl === "https://www.youtube.com/shorts/fajita")!;
  advanceJob(fakes.store, job.id, { status: "done", stepLabel: `${title} is on your Menu`, recipeId });
  await screen.findByRole("heading", { name: "Recipe added" });
}

/** Lemon Butter Salmon has food the person avoids, and the week's Box has room for it. */
function salmonWithMilk(fakes: ReturnType<typeof createFakeAdapters>) {
  const salmon = fakes.store.recipes.get("r_lemon_butter_salmon")!;
  fakes.store.recipes.set(salmon.id, { ...salmon, warnings: ["Contains milk, which you avoid."] });
  fakes.store.menus.set("2026-W49", { ...fakes.store.menus.get("2026-W49")!, picks: [] });
}

test("an import that contains food you avoid is added and says so, also once it's in the Box", async () => {
  const fakes = renderScreen();
  salmonWithMilk(fakes);
  await importDone(fakes, "r_lemon_butter_salmon", "Lemon Butter Salmon");
  expect(await screen.findByText("Contains milk, which you avoid.")).toBeInTheDocument();

  fireEvent.click(screen.getByRole("button", { name: "Add to my Box" }));
  expect(await screen.findByText("It's in your Box.")).toBeInTheDocument();
  expect(screen.getByText("Contains milk, which you avoid.")).toBeInTheDocument();
});

test("an import it can't check for food you avoid says that, and Try again checks it", async () => {
  const fakes = renderScreen();
  salmonWithMilk(fakes);
  vi.spyOn(fakes.recipe, "get").mockRejectedValueOnce(new Error("the recipe can't be read"));
  await importDone(fakes, "r_lemon_butter_salmon", "Lemon Butter Salmon");
  expect(await screen.findByRole("alert")).toHaveTextContent("the recipe can't be read");

  fireEvent.click(screen.getByRole("button", { name: "Try again" }));
  expect(await screen.findByText("Contains milk, which you avoid.")).toBeInTheDocument();
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
});

test("Add to my Box picks the import into the week's Box, with See the Menu next to it", async () => {
  const fakes = renderScreen();
  const w49 = fakes.store.menus.get("2026-W49")!;
  fakes.store.menus.set("2026-W49", { ...w49, picks: ["r_honey_garlic_chicken"] });
  await importDone(fakes, "r_steak_fajita_bowls", "Steak Fajita Bowls");

  const see = screen.getByRole("link", { name: "See the Menu" });
  expect(see).toHaveAttribute("href", expect.stringContaining("2026-W49"));
  fireEvent.click(screen.getByRole("button", { name: "Add to my Box" }));

  expect(await screen.findByText("It's in your Box.")).toBeInTheDocument();
  expect(screen.getByRole("link", { name: "See your box" })).toHaveAttribute("href", expect.stringContaining("2026-W49"));
  expect(screen.getByRole("link", { name: "See the Menu" })).toBeInTheDocument();
  expect(fakes.store.menus.get("2026-W49")!.picks).toEqual(["r_honey_garlic_chicken", "r_steak_fajita_bowls"]);
  expect(screen.queryByRole("heading", { name: "Your Box is full" })).not.toBeInTheDocument();
});

test("a full Box says so and offers to swap one picked recipe out", async () => {
  const fakes = renderScreen();
  // The fixture week already holds its 3 picks (the Plan's recipes per week).
  const before = fakes.store.menus.get("2026-W49")!.picks;
  expect(before).toHaveLength(3);
  await importDone(fakes, "r_steak_fajita_bowls", "Steak Fajita Bowls");

  fireEvent.click(screen.getByRole("button", { name: "Add to my Box" }));
  expect(await screen.findByRole("heading", { name: "Your Box is full" })).toBeInTheDocument();
  expect(fakes.store.menus.get("2026-W49")!.picks).toEqual(before);
  const choices = within(screen.getByRole("list", { name: "Recipes in your Box" })).getAllByRole("listitem");
  expect(choices.map((li) => li.querySelector("strong")?.textContent)).toEqual(["Honey Garlic Chicken", "Black Bean & Sweet Potato Tacos", "Lemon Butter Salmon"]);
  expect(screen.getByRole("link", { name: "See the Menu" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Add to my Box" })).toBeDisabled();

  // "Keep my Box as it is" closes the choice and changes nothing.
  fireEvent.click(screen.getByRole("button", { name: "Keep my Box as it is" }));
  expect(screen.queryByRole("heading", { name: "Your Box is full" })).not.toBeInTheDocument();
  expect(fakes.store.menus.get("2026-W49")!.picks).toEqual(before);

  fireEvent.click(screen.getByRole("button", { name: "Add to my Box" }));
  fireEvent.click(await screen.findByRole("button", { name: "Swap out Lemon Butter Salmon" }));
  expect(await screen.findByText("It's in your Box.")).toBeInTheDocument();
  expect(fakes.store.menus.get("2026-W49")!.picks).toEqual(["r_honey_garlic_chicken", "r_sweet_potato_tacos", "r_steak_fajita_bowls"]);
  expect(screen.queryByRole("heading", { name: "Your Box is full" })).not.toBeInTheDocument();
});
