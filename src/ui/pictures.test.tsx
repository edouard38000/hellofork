// Pictures (ticket #104): the dish card is drawn from the core's DishPicture, the same picture always draws the same
// SVG and two different Recipes draw different ones; every icon name the core sends resolves to a bundled file;
// an unknown name falls back to the generic jar. All local: the URLs point at the bundled icon set.
import { render } from "@testing-library/react";
import type { DishPicture as Data, Recipe } from "../contract";
import recipesJson from "../data/fixtures/recipes.json";
import menuJson from "../data/fixtures/menu.json";
import boxJson from "../data/fixtures/box.json";
import { DishPicture, FoodIcon, GENERIC_ICON, iconUrl } from "./pictures";

const recipes = recipesJson as unknown as Recipe[];
const draw = (picture: Data, alt = "Dish") => render(<DishPicture picture={picture} alt={alt} />).container.innerHTML;

test("the same picture draws the same SVG, and different Recipes draw different ones", () => {
  const [a, b] = recipes;
  expect(draw(a.picture)).toBe(draw(structuredClone(a.picture)));
  expect(draw(a.picture)).not.toBe(draw(b.picture));
  const svg = render(<DishPicture picture={a.picture} alt={a.title} />).getByRole("img", { name: a.title });
  expect(svg.tagName.toLowerCase()).toBe("svg");
  expect(svg.querySelector("rect")?.getAttribute("fill")).toBe(a.picture.background);
  const images = [...svg.querySelectorAll("image")].map((i) => i.getAttribute("href"));
  expect(images).toEqual(a.picture.icons.map(iconUrl));
});

test("every icon the fixtures name is a bundled file, and nothing points off the machine", () => {
  const names = new Set<string>([GENERIC_ICON]);
  for (const r of recipes) {
    r.picture.icons.forEach((n) => names.add(n));
    Object.values(r.ingredientIcons).forEach((n) => names.add(n));
  }
  for (const c of menuJson.cards) c.picture.icons.forEach((n) => names.add(n));
  for (const l of boxJson.lines) names.add(l.icon);
  for (const n of names) {
    const url = iconUrl(n);
    expect(url, n).toBeTruthy();
    expect(url, n).not.toMatch(/^https?:/);
    if (n !== GENERIC_ICON) expect(url, n).not.toBe(iconUrl(GENERIC_ICON));
  }
});

test("an unknown or missing icon is the generic jar, and a missing picture is a plate", () => {
  const { container } = render(
    <>
      <FoodIcon name="no-such-icon" />
      <FoodIcon name={undefined} />
    </>,
  );
  for (const img of container.querySelectorAll("img")) {
    expect(img.getAttribute("src")).toBe(iconUrl(GENERIC_ICON));
    expect(img.getAttribute("alt")).toBe("");
  }
  const svg = render(<DishPicture picture={null} alt="Unknown dish" />).getByRole("img", { name: "Unknown dish" });
  expect(svg.querySelectorAll("image")).toHaveLength(1);
  expect(svg.querySelector("image")?.getAttribute("href")).toBe(iconUrl("plate"));
});
