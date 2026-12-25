// Shared by the Recipe page, cook mode (ticket #9) and the Menu's quick view (ticket #61): loading a Recipe (polling
// while the Agent writes it), the people count the cook chose, step text with bold ingredient names, an ingredient's
// "contains" mark, what it contains that the person avoids, the meta row, the ingredient lists with the Pantry split,
// the nutrition table, the allergen badges, the "being written" note with Write it now, and a few icons of their own.
import { Fragment, useEffect, useState, type ReactNode } from "react";
import type { Ingredient, Nutrition, NutritionSources, People, Recipe, RecipeCard, RecipeId, ScaledRecipe, WeekId } from "../../contract";
import { PEOPLE } from "../../contract";
import { useAdapters } from "../../adapters";
import { highlight } from "../../lib/cook";
import { formatAmount, minutesLabel, num } from "../../lib/format";
import { Icon } from "../../ui/Icon";
import { FoodIcon } from "../../ui/pictures";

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

/** What the core says about food the person avoids in this Recipe (`Recipe.warnings`); nothing when it says nothing. */
export function RecipeWarnings({ warnings }: { warnings?: readonly string[] }) {
  if (!warnings?.length) return null;
  return (
    <div className="notice notice--warn" role="status">
      <Icon name="alert" />
      <div className="notice__body">
        {warnings.map((w) => (
          <p key={w}>{w}</p>
        ))}
      </div>
    </div>
  );
}

/** Total time, prep time, calories and difficulty, with their icons. */
export function RecipeMeta({ recipe }: { recipe: Pick<Recipe, "totalMinutes" | "prepMinutes" | "nutrition" | "difficulty"> }) {
  return (
    <dl className="rx-meta">
      <div>
        <dt>
          <Icon name="clock" size={22} /> Total time
        </dt>
        <dd>{minutesLabel(recipe.totalMinutes)}</dd>
      </div>
      <div>
        <dt>
          <Glyph name="knife" /> Prep time
        </dt>
        <dd>{minutesLabel(recipe.prepMinutes)}</dd>
      </div>
      <div>
        <dt>
          <Glyph name="flame" /> Calories
        </dt>
        <dd>{Math.round(recipe.nutrition.energyKcal)} kcal</dd>
      </div>
      <div>
        <dt>
          <Glyph name="gauge" /> Difficulty
        </dt>
        <dd>{DIFFICULTY_LABEL[recipe.difficulty]}</dd>
      </div>
    </dl>
  );
}

function IngredientRow({ ing, icon }: { ing: Ingredient; icon: string | undefined }) {
  return (
    <li className="rx-ing">
      <FoodIcon name={icon} size={32} className="rx-ing__icon" />
      <span className="rx-ing__amount num">{formatAmount(ing.amount, ing.unit)}</span>
      <span className="rx-ing__name">
        {ing.name}
        {ing.note ? <span className="rx-ing__note"> · {ing.note}</span> : null}
        <ContainsMark allergens={ing.contains} />
      </span>
    </li>
  );
}

/** The ingredients in the box, then the Pantry items under "Not included in your delivery" (an `h3`, or `Sub`),
 *  each with its icon from `icons` (`Recipe.ingredientIcons`, by ingredient id; the generic jar when missing). */
export function IngredientLists({ ingredients, icons, Sub = "h3" }: { ingredients: Ingredient[]; icons: Record<string, string>; Sub?: "h3" | "h4" }) {
  const inBox = ingredients.filter((i) => !i.pantry);
  const pantry = ingredients.filter((i) => i.pantry);
  return (
    <>
      <ul className="rx-ing-list" aria-label="In your box">
        {inBox.map((i) => (
          <IngredientRow key={i.id} ing={i} icon={icons[i.id]} />
        ))}
      </ul>
      {pantry.length ? (
        <>
          <Sub className="rx-sub">Not included in your delivery</Sub>
          <ul className="rx-ing-list rx-ing-list--pantry" aria-label="Not included in your delivery">
            {pantry.map((i) => (
              <IngredientRow key={i.id} ing={i} icon={icons[i.id]} />
            ))}
          </ul>
        </>
      ) : null}
    </>
  );
}

const NUTRITION: { key: keyof Nutrition; label: string; unit: string }[] = [
  { key: "energyKcal", label: "Calories", unit: "kcal" },
  { key: "fatG", label: "Fat", unit: "g" },
  { key: "saturatedFatG", label: "Saturated Fat", unit: "g" },
  { key: "carbohydrateG", label: "Carbohydrate", unit: "g" },
  { key: "sugarG", label: "Sugar", unit: "g" },
  { key: "dietaryFiberG", label: "Dietary Fiber", unit: "g" },
  { key: "proteinG", label: "Protein", unit: "g" },
  { key: "cholesterolMg", label: "Cholesterol", unit: "mg" },
  { key: "sodiumMg", label: "Sodium", unit: "mg" },
];

/** The words on a figure that is the Agent's, not HelloFork's (ticket #105). */
export const AGENT_ESTIMATE = "Agent's estimate";

/** The words under HelloFork's sodium figure when it counts the core's default for salt to taste (ticket #125). */
export const SALT_ASSUMED = "Includes ¼ tsp salt (to taste)";

/** Nutrition per serving. With `sources` (the Recipe page), each figure the Agent gave rather than HelloFork's
 *  USDA calculation says "Agent's estimate", and a note under the table says where the figures come from; with
 *  `saltAssumed`, HelloFork's sodium says it counts ¼ tsp of salt per serving for salt to taste. */
export function NutritionTable({
  nutrition,
  sources,
  saltAssumed,
}: {
  nutrition: Nutrition;
  sources?: NutritionSources;
  saltAssumed?: boolean;
}) {
  const agent = NUTRITION.filter((n) => sources?.[n.key] === "agent").length;
  return (
    <>
      <table className="rx-nutrition">
        <tbody>
          {NUTRITION.map((n) => (
            <tr key={n.key} className={sources?.[n.key] === "agent" ? "rx-nut--agent" : undefined}>
              <th scope="row">{n.label}</th>
              <td className="num">
                {num(Math.round(nutrition[n.key]))} {n.unit}
                {sources?.[n.key] === "agent" ? (
                  <span className="rx-nut-src">{AGENT_ESTIMATE}</span>
                ) : saltAssumed && sources && n.key === "sodiumMg" ? (
                  <span className="rx-nut-src">{SALT_ASSUMED}</span>
                ) : null}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {sources ? (
        <p className="muted rx-small rx-nut-note">
          {agent === 0
            ? "Worked out by HelloFork from the ingredients, with USDA data."
            : agent === NUTRITION.length
              ? "Your Agent's estimate: HelloFork's USDA table doesn't know every ingredient in this recipe."
              : "Worked out by HelloFork from the ingredients, with USDA data. Figures marked “Agent's estimate” are your Agent's: USDA's table can't give them for every ingredient."}
          {saltAssumed && sources?.sodiumMg !== "agent"
            ? " Salt “to taste” has no amount, so sodium counts ¼ teaspoon of salt per serving."
            : null}
        </p>
      ) : null}
    </>
  );
}

/** The Recipe's allergens as badges, or a line saying it has none of the 9 major ones. */
export function AllergenBadges({ allergens }: { allergens: readonly string[] }) {
  return allergens.length ? (
    <ul className="rx-allergens">
      {allergens.map((a) => (
        <li key={a} className="badge">
          {allergenLabel(a)}
        </li>
      ))}
    </ul>
  ) : (
    <p className="muted">None of the 9 major allergens.</p>
  );
}

/** The Recipe isn't saved yet: being written, waiting in the queue, or failed. "Write it now" starts it
 *  (`recipe.write`) unless the Agent is already on it. */
export function WritingNote({ id, card }: { id: RecipeId; card: RecipeCard | null }) {
  const { recipe } = useAdapters();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const status = card?.recipeStatus ?? null;
  const writing = status === "writing" || busy;
  const write = () => {
    setBusy(true);
    setError(null);
    recipe
      .write(id)
      .catch((e: unknown) => setError(e instanceof Error ? e.message : String(e)))
      .finally(() => setBusy(false));
  };
  return (
    <>
      <p className="muted">
        {status === "failed"
          ? "Your AI couldn't write this recipe. Try again."
          : status === "writing"
            ? "Your AI is writing this recipe. It shows up here as soon as it's ready."
            : "Your AI writes this recipe soon. It shows up here as soon as it's ready."}
      </p>
      {error ? <p className="notice notice--danger">{error}</p> : null}
      <button type="button" className="btn btn--secondary" disabled={writing} onClick={write}>
        {writing ? "Writing it now" : status === "failed" ? "Try again" : "Write it now"}
      </button>
    </>
  );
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
