// The Menu's quick view (ticket #61) against the test-only fake adapters: a card opens it over the Menu with the
// card in the URL; it closes with ×, the backdrop, Escape and Back, giving focus back to the card; an unwritten
// Recipe shows the card and Write it now; Add from it moves the counter; at phone width it is a full-screen sheet.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { setPhone } from "../../adapters/transport";
import { MenuScreen } from "./MenuScreen";
import { parseView, viewHref } from "./QuickView";

const WEEK = "2026-W49";
const ID = "r_honey_garlic_chicken";
const MENU = `#/menu?week=${WEEK}`;

function renderMenu(fakes = createFakeAdapters()) {
  render(
    <AdaptersProvider value={fakes}>
      <MenuScreen week={WEEK} />
    </AdaptersProvider>,
  );
  return fakes;
}

const cardLink = (title: string) => within(screen.getByRole("article", { name: title })).getAllByRole("link")[0];
const dialog = () => screen.getByRole("dialog");

async function openCard(title: string) {
  await screen.findByRole("article", { name: title });
  fireEvent.click(cardLink(title));
  return screen.findByRole("dialog", { name: title });
}

beforeEach(() => {
  sessionStorage.clear();
  location.hash = MENU;
});

afterEach(() => {
  setPhone(null);
  Object.assign(window, { innerWidth: 1024, innerHeight: 768 });
  location.hash = "";
});

test("the view parameter round-trips through the Menu's hash", () => {
  expect(viewHref(WEEK, ID)).toBe(`#/menu?week=${WEEK}&view=${ID}`);
  expect(parseView(viewHref(WEEK, ID))).toBe(ID);
  expect(parseView(MENU)).toBeNull();
  expect(parseView(`#/recipe/${ID}?view=${ID}`)).toBeNull();
});

test("a card click opens the quick view over the Menu, with the card in the URL", async () => {
  renderMenu();
  const view = await openCard("Honey Garlic Chicken");
  expect(location.hash).toBe(viewHref(WEEK, ID));
  // The Menu stays underneath.
  expect(screen.getByRole("heading", { level: 1, name: /Menu for/ })).toBeInTheDocument();

  const v = within(view);
  expect(v.getByRole("heading", { level: 2, name: "Honey Garlic Chicken" })).toBeInTheDocument();
  expect(v.getByText("with Roasted Broccoli & Jasmine Rice")).toBeInTheDocument();
  // Meta row: total, prep, calories (also in the nutrition table), difficulty.
  expect(await v.findByText("Total time")).toBeInTheDocument();
  expect(v.getByText("Prep time")).toBeInTheDocument();
  expect(v.getAllByText("706 kcal")).toHaveLength(2);
  expect(v.getByText("Easy")).toBeInTheDocument();
  expect(v.getByText("Soy")).toBeInTheDocument();
  // Ingredients for the Plan's 2 people, Pantry items apart, with their "contains" marks.
  expect(v.getByText("For 2 people")).toBeInTheDocument();
  const box = within(v.getByRole("list", { name: "In your box" }));
  expect(await box.findByText("12 oz")).toBeInTheDocument();
  expect(within(v.getByRole("list", { name: "Not included in your delivery" })).getByText("Salt")).toBeInTheDocument();
  expect(v.getByText("Contains soy, wheat")).toBeInTheDocument();
  expect(within(v.getByRole("table")).getByText("Protein")).toBeInTheDocument();
  expect(v.getByRole("link", { name: /Open the full recipe/ })).toHaveAttribute("href", `#/recipe/${ID}?week=${WEEK}`);

  // Steps stay folded until asked for.
  const see = v.getByRole("button", { name: "See the steps" });
  expect(see).toHaveAttribute("aria-expanded", "false");
  expect(v.queryByRole("list", { name: "Steps" })).not.toBeInTheDocument();
  fireEvent.click(see);
  const steps = within(v.getByRole("list", { name: "Steps" }));
  expect(steps.getAllByRole("listitem")).toHaveLength(6);
  expect(steps.getByRole("heading", { name: "Cook the rice" })).toBeInTheDocument();
});

test("says what the Recipe contains that you avoid", async () => {
  const fakes = createFakeAdapters();
  fakes.store.recipes.set(ID, { ...fakes.store.recipes.get(ID)!, warnings: ["Contains soy, which you avoid."] });
  renderMenu(fakes);
  const view = within(await openCard("Honey Garlic Chicken"));
  expect(await view.findByText("Contains soy, which you avoid.")).toBeInTheDocument();
});

test("opens from the keyboard: the card body is a native link, whose Enter the browser turns into a click", async () => {
  renderMenu();
  await screen.findByRole("article", { name: "Honey Garlic Chicken" });
  const link = cardLink("Honey Garlic Chicken");
  expect(link.tagName).toBe("A");
  expect(link).toHaveAttribute("href");
  link.focus();
  expect(link).toHaveFocus();
  // jsdom doesn't turn Enter into a click; this is the click a browser sends for it (detail 0: no pointer).
  fireEvent.click(link, { detail: 0 });
  expect(await screen.findByRole("dialog", { name: "Honey Garlic Chicken" })).toBeInTheDocument();
});

test("a modified click leaves the full page to the browser (new tab)", async () => {
  renderMenu();
  await screen.findByRole("article", { name: "Honey Garlic Chicken" });
  const link = cardLink("Honey Garlic Chicken");
  expect(link).toHaveAttribute("href", `#/recipe/${ID}?week=${WEEK}`);
  // Seen after React's handler; stop jsdom's own navigation so it can't leak into the next test.
  let leftToBrowser = false;
  const after = (e: MouseEvent) => {
    leftToBrowser = !e.defaultPrevented;
    e.preventDefault();
  };
  window.addEventListener("click", after);
  fireEvent.click(link, { metaKey: true });
  window.removeEventListener("click", after);
  expect(leftToBrowser).toBe(true);
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
});

test.each([
  ["the × button", () => fireEvent.click(within(dialog()).getByRole("button", { name: "Close" }))],
  [
    "a click on the backdrop",
    () => {
      fireEvent.mouseDown(dialog());
      fireEvent.click(dialog());
    },
  ],
  ["Escape", () => fireEvent.keyDown(document.activeElement ?? dialog(), { key: "Escape" })],
  ["the browser's close request", () => fireEvent(dialog(), new Event("cancel", { cancelable: true }))],
  ["Back", () => history.back()],
])("closes with %s and gives focus back to the card", async (_, close) => {
  renderMenu();
  await openCard("Honey Garlic Chicken");
  close();
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(location.hash).toBe(MENU);
  expect(cardLink("Honey Garlic Chicken")).toHaveFocus();
});

test("a click inside the panel, or a drag from it to the backdrop, doesn't close it", async () => {
  renderMenu();
  const view = await openCard("Honey Garlic Chicken");
  const title = within(view).getByRole("heading", { level: 2 });
  fireEvent.mouseDown(title);
  fireEvent.click(title);
  fireEvent.mouseDown(title);
  fireEvent.mouseUp(view);
  fireEvent.click(view);
  expect(screen.getByRole("dialog")).toBeInTheDocument();
});

test("a link with the card in it opens the quick view; closing it stays on the Menu", async () => {
  location.hash = viewHref(WEEK, ID);
  renderMenu();
  expect(await screen.findByRole("dialog", { name: "Honey Garlic Chicken" })).toBeInTheDocument();
  fireEvent.click(within(dialog()).getByRole("button", { name: "Close" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(location.hash).toBe(MENU);
});

test("a Recipe not written yet shows the card and the being-written note with Write it now", async () => {
  const fakes = createFakeAdapters();
  fakes.store.recipes.delete(ID);
  const menu = fakes.store.menus.get(WEEK)!;
  menu.cards = menu.cards.map((c) => (c.id === ID ? { ...c, recipeStatus: "card" } : c));
  renderMenu(fakes);
  const v = within(await openCard("Honey Garlic Chicken"));
  expect(await v.findByText(/Your AI writes this recipe soon/)).toBeInTheDocument();
  expect(v.getByText(/35 min · 640 cal/)).toBeInTheDocument();
  expect(v.getByText("with Roasted Broccoli & Jasmine Rice")).toBeInTheDocument();
  expect(v.queryByRole("button", { name: "See the steps" })).not.toBeInTheDocument();
  fireEvent.click(v.getByRole("button", { name: "Write it now" }));
  await waitFor(() => expect([...fakes.store.jobs.values()].some((j) => j.kind === "recipe" && j.recipeId === ID)).toBe(true));
});

test("Add and Remove from the quick view move the picks counter", async () => {
  const fakes = renderMenu();
  const v = within(await openCard("Lemon Butter Salmon"));
  expect(screen.getByText("3 of 3")).toBeInTheDocument();
  fireEvent.click(v.getByRole("button", { name: /Added/ }));
  await waitFor(() => expect(screen.getByText("2 of 3")).toBeInTheDocument());
  const add = v.getByRole("button", { name: /^Add$/ });
  expect(add).toHaveAttribute("aria-pressed", "false");
  fireEvent.click(add);
  await waitFor(() => expect(screen.getByText("3 of 3")).toBeInTheDocument());
  expect(fakes.store.menus.get(WEEK)?.picks).toContain("r_lemon_butter_salmon");
  // A full box: a fourth recipe can't be added from its quick view either.
  fireEvent.click(within(dialog()).getByRole("button", { name: "Close" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  const steak = within(await openCard("Steak Fajita Bowls"));
  expect(steak.getByRole("button", { name: /^Add$/ })).toBeDisabled();
});

test("Swap from the quick view closes it and swaps the card", async () => {
  renderMenu();
  const v = within(await openCard("Honey Garlic Chicken"));
  fireEvent.click(v.getByRole("button", { name: /Swap/ }));
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(await screen.findByRole("article", { name: "Swapped Honey Garlic Chicken" })).toBeInTheDocument();
});

test("at phone width it is a full-screen sheet; on a wide screen a centred modal", async () => {
  renderMenu();
  await openCard("Honey Garlic Chicken");
  expect(dialog()).not.toHaveClass("modal--sheet");
  Object.assign(window, { innerWidth: 390, innerHeight: 844 });
  fireEvent(window, new Event("resize"));
  await waitFor(() => expect(dialog()).toHaveClass("modal--sheet"));
});

test("in the Phone companion it is a full-screen sheet at any width", async () => {
  setPhone(true);
  renderMenu();
  await openCard("Honey Garlic Chicken");
  expect(dialog()).toHaveClass("modal--sheet");
});

// Ticket #104: the title sits on the panel under the dish's picture, never laid over it, and passes WCAG AA.
const hex = (css: string, token: string) => css.match(new RegExp(`${token}:\\s*(#[0-9a-f]{6})`, "i"))?.[1] ?? "";
function luminance(colour: string) {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(colour.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
function contrast(a: string, b: string) {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

test("the quick view's title is under the picture, on the panel, and passes contrast", async () => {
  renderMenu();
  const view = await openCard("Honey Garlic Chicken");
  const title = within(view).getByRole("heading", { level: 2, name: "Honey Garlic Chicken" });
  const picture = within(view).getByRole("img", { name: "Honey Garlic Chicken" });
  expect(picture.tagName.toLowerCase()).toBe("svg");
  // Not inside the picture's box, and after it in reading order.
  expect(picture.closest(".qv__hero")?.contains(title)).toBe(false);
  expect(picture.compareDocumentPosition(title) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

  const { default: styles } = await import("../../styles.css?raw");
  const { default: qv } = await import("./quick-view.css?raw");
  const block = qv.match(/\.qv__titles \{([^}]*)\}/)?.[1] ?? "";
  expect(block).not.toMatch(/position:\s*absolute/);
  expect(block).toMatch(/background:\s*var\(--hf-surface\)/);
  expect(block).toMatch(/color:\s*var\(--hf-ink\)/);
  const surface = hex(styles, "--hf-surface");
  expect(contrast(hex(styles, "--hf-ink"), surface)).toBeGreaterThanOrEqual(4.5);
  // The subtitle, in plum-soft, too.
  expect(qv.match(/\.qv__subtitle \{([^}]*)\}/)?.[1]).toMatch(/color:\s*var\(--hf-muted\)/);
  expect(contrast(hex(styles, "--hf-muted"), surface)).toBeGreaterThanOrEqual(4.5);
});

test("Save in the quick view puts the Recipe in the Cookbook, and pressing it again takes it out (#108)", async () => {
  const fakes = renderMenu();
  await openCard("Honey Garlic Chicken");
  const save = await within(dialog()).findByRole("button", { name: "Save" });
  await waitFor(() => expect(save).toBeEnabled());
  expect(save).toHaveAttribute("aria-pressed", "false");
  fireEvent.click(save);
  await waitFor(() => expect(within(dialog()).getByRole("button", { name: "Saved" })).toHaveAttribute("aria-pressed", "true"));
  expect(fakes.store.cookbook.get(ID)?.source).toBe("saved");
  fireEvent.click(within(dialog()).getByRole("button", { name: "Saved" }));
  await waitFor(() => expect(within(dialog()).getByRole("button", { name: "Save" })).toHaveAttribute("aria-pressed", "false"));
  expect(fakes.store.cookbook.has(ID)).toBe(false);
});

// ticket #150: the Menu quick view keeps its steps plain: no Step pictures there.
test("the quick view's steps show no Step pictures (#150)", async () => {
  renderMenu();
  const view = await openCard("Honey Garlic Chicken");
  fireEvent.click(within(view).getByRole("button", { name: "See the steps" }));
  const steps = within(view).getByRole("list", { name: "Steps" });
  expect(within(steps).getAllByRole("listitem")).toHaveLength(6);
  expect(steps.querySelector(".step-picture")).toBeNull();
});
// end ticket #150
