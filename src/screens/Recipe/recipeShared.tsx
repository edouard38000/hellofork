// Shared by the Recipe page and cook mode (ticket #9): loading a Recipe (polling while the Agent writes it),
// the people count the cook chose, step text with bold ingredient names, an ingredient's "contains" mark, and a
// few icons of their own.
import { Fragment, useEffect, useState, type ReactNode } from "react";
import type { Ingredient, People, Recipe, RecipeCard, RecipeId, ScaledRecipe, WeekId } from "../../contract";
import { PEOPLE } from "../../contract";
import { useAdapters } from "../../adapters";
import { highlight } from "../../lib/cook";

const PEOPLE_KEY = (id: RecipeId) => `hellofork.people.${id}`;

/** The people count last chosen for this Recipe in this tab (the page's switch carries into cook mode). */
export function savedPeople(id: RecipeId): People | null {
  try {
    const v = Number(sessionStorage.getItem(PEOPLE_KEY(id)));
    return (PEOPLE as readonly number[]).includes(v) ? (v as People) : null;
  } catch {
    return null;
  }
}

function savePeople(id: RecipeId, people: People) {
  try {
    sessionStorage.setItem(PEOPLE_KEY(id), String(people));
  } catch {
    // Private mode: the switch still works for this page.
  }
}

export interface RecipeState {
  /** The Recipe, scaled for `people` once the core answered (base amounts until then). */
  recipe: Recipe | ScaledRecipe | null;
  /** Still being written by the Agent: `recipe.get` answered null. */
  writing: boolean;
  error: string | null;
  people: People;
  setPeople: (p: People) => void;
  /** The Recipe's card on `week`'s Menu (its title while the Recipe is written, its cooked mark). */
  card: RecipeCard | null;
}

/** Loads a Recipe and keeps it scaled for the chosen people (`recipe.scale`). Polls every 2 s while the Agent
 *  is still writing it. People start at the last choice, else the Plan's, else 2. */
export function useRecipe(id: RecipeId, week?: WeekId): RecipeState {
  const { recipe: api, menu } = useAdapters();
  const [base, setBase] = useState<Recipe | null>(null);
  const [scaled, setScaled] = useState<ScaledRecipe | null>(null);
  const [writing, setWriting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [people, setPeopleState] = useState<People>(() => savedPeople(id) ?? 2);
  const [card, setCard] = useState<RecipeCard | null>(null);
  // Counts the polls while the Recipe is missing, so the card (its recipeStatus) is read again each time.
  const [tick, setTick] = useState(0);

  // The Plan's people, unless the cook already chose.
  useEffect(() => {
    if (savedPeople(id)) return;
    let live = true;
    menu.getPlan().then(
      (plan) => live && plan && !savedPeople(id) && setPeopleState(plan.people),
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [id, menu]);

  // The Recipe, polled while it is being written.
  useEffect(() => {
    let live = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    setBase(null);
    setScaled(null);
    const load = () => {
      api.get(id).then(
        (r) => {
          if (!live) return;
          if (r) {
            setBase(r);
            setWriting(false);
          } else {
            setWriting(true);
            setTick((t) => t + 1);
            timer = setTimeout(load, 2000);
          }
        },
        (e: unknown) => live && setError(e instanceof Error ? e.message : String(e)),
      );
    };
    load();
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [id, api]);

  // The card on the week's Menu: read on open and on every poll while the Recipe is missing.
  useEffect(() => setCard(null), [week, id]);
  useEffect(() => {
    if (!week) return;
    let live = true;
    menu.getMenu(week).then(
      (m) => live && setCard(m.cards.find((c) => c.id === id) ?? null),
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [week, id, menu, tick]);

  // Amounts for the chosen people, from the core.
  useEffect(() => {
    if (!base) return;
    let live = true;
    api.scale(id, people).then(
      (s) => live && setScaled(s),
      (e: unknown) => live && setError(e instanceof Error ? e.message : String(e)),
    );
    return () => {
      live = false;
    };
  }, [base, id, people, api]);

  const setPeople = (p: People) => {
    savePeople(id, p);
    setPeopleState(p);
  };
  const recipe = scaled && scaled.people === people ? scaled : base;
  return { recipe, writing, error, people, setPeople, card };
}

/** Step text with ingredient names in bold: the Agent's `**bold**` if it used it, else the step's ingredients. */
export function StepText({ text, ingredients }: { text: string; ingredients: Pick<Ingredient, "name">[] }): ReactNode {
  if (text.includes("**")) {
    return text.split(/(\*\*[^*]+\*\*)/g).map((part, i) =>
      part.startsWith("**") && part.endsWith("**") ? <strong key={i}>{part.slice(2, -2)}</strong> : <Fragment key={i}>{part}</Fragment>,
    );
  }
  return highlight(text, ingredients).map((p, i) => (p.hit ? <strong key={i}>{p.text}</strong> : <Fragment key={i}>{p.text}</Fragment>));
}

/** The ingredients a step uses, as the Agent listed them. */
export function stepIngredients(recipe: Recipe, ingredientIds: string[]): Ingredient[] {
  return ingredientIds.map((i) => recipe.ingredients.find((x) => x.id === i)).filter((x): x is Ingredient => !!x);
}

export const DIFFICULTY_LABEL = { easy: "Easy", medium: "Medium", hard: "Hard" } as const;

const ALLERGEN_LABEL: Record<string, string> = {
  milk: "Milk",
  eggs: "Eggs",
  fish: "Fish",
  shellfish: "Shellfish",
  tree_nuts: "Tree nuts",
  peanuts: "Peanuts",
  wheat: "Wheat",
  soy: "Soy",
  sesame: "Sesame",
};
export const allergenLabel = (a: string) => ALLERGEN_LABEL[a] ?? a;

/** "Contains soy, wheat" after an ingredient that has allergens (ticket #59); nothing for none, or for Recipes
 *  saved before ingredients carried them. */
export function ContainsMark({ allergens }: { allergens?: readonly string[] }) {
  if (!allergens?.length) return null;
  return <span className="contains-mark">Contains {allergens.map((a) => allergenLabel(a).toLowerCase()).join(", ")}</span>;
}

/** Icons the shared kit doesn't have, drawn on its 24px grid with its stroke. */
const GLYPHS = {
  flame: <path d="M12 21c-3.6 0-6-2.4-6-5.6 0-3.1 2.2-4.6 3.2-7.4.5 1.6 1.5 2.6 2.4 3 .2-3 1.6-5.6 3.9-8 .2 3 3.5 5.6 3.5 9.9 0 4.2-3 8.1-7 8.1z" />,
  gauge: (
    <>
      <path d="M4 17a8 8 0 1116 0" />
      <path d="M12 17l4-5" />
    </>
  ),
  knife: <path d="M4 20L16.5 7.5a2.8 2.8 0 014 4L18 14h-3l-7 6z" />,
  play: <path d="M8 5.5v13l11-6.5z" />,
  pause: <path d="M8 5v14M16 5v14" />,
  timer: (
    <>
      <circle cx="12" cy="13.5" r="7" />
      <path d="M12 10v3.5l2.5 1.5M10 3.5h4" />
    </>
  ),
  next: <path d="M9 6l6 6-6 6" />,
} as const;

export type GlyphName = keyof typeof GLYPHS;

export function Glyph({ name, size = 22 }: { name: GlyphName; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.75} strokeLinecap="round" strokeLinejoin="round" aria-hidden focusable="false">
      {GLYPHS[name]}
    </svg>
  );
}
