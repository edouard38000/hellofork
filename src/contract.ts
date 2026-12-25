// HelloFork's shared contract (ticket #2). FROZEN: change it only through the orchestrator (docs/STATUS.md).
//
//   1. The screen list (`ScreenId`, `SCREENS`).
//   2. The data types, named after GLOSSARY.md: Plan, Menu, Recipe, Ingredient, Box, Pantry item (a Box line with
//      `pantry: true`), Store, Order, Agent, Phone companion, Video import.
//   3. One adapter interface per service: Agent, Plan/Menu, Recipe, Box/Order, Video import,
//      Phone companion, Settings (+ Jobs, shared by the long-running ones).
//
// The Rust core (crates/hellofork-core) mirrors every type with serde, so the JSON crosses unchanged.
// JSON rules, both sides: field names camelCase, enum values snake_case, optional values are `null` (never left
// out), times are RFC 3339 strings, a week is an ISO week id ("2026-W49", weeks start on Monday).
// src/data/fixtures/*.json is parsed by a Rust test and validated by a TS test against the Rust JSON Schema.
//
// Every adapter method is one core API method, named "<service>.<method>" (`CoreMethod` below). The real adapters
// call it through a transport (Tauri `invoke` on the desktop, HTTP to the Phone companion on the phone); screens
// import adapters only and never know which. Until its ticket lands, a method rejects with
// `CoreError { code: "not_built_yet" }`.

// ---------------------------------------------------------------- 1. Screens

export type ScreenId =
  | "welcome" //       onboarding: what HelloFork is, "free, no subscription"             (#5)
  | "agent" //         onboarding: choose your AI, install and sign-in status             (#5)
  | "instacart" //     onboarding: connect Instacart to the Agent, reach check            (#5)
  | "store" //         onboarding: pick your Store                                        (#5)
  | "plan" //          Plan picker: preferences, people, recipes per week, avoid, summary (#8)
  | "menu" //          Menu: week tabs, card grid, filters, picks counter, swap           (#8)
  | "recipe" //        recipe page: people switch, ingredients, nutrition, steps          (#9)
  | "cook" //          cook mode: one step at a time, timers, mark as cooked              (#9)
  | "box" //           Box: merged ingredients, Pantry items, checklist                   (#7)
  | "order" //         Order: cart question, result, checkout link, or Store list         (#10)
  | "past-weeks" //    Past weeks: earlier picks, cooked marks, Orders, re-add            (#11)
  | "cookbook" //      Cookbook: saved and imported recipes, ratings, put on a week       (#108)
  | "video-import" //  Video import: paste a link, progress, result                       (#12)
  | "phone" //         Phone companion: "Open on your phone" QR code                      (#13)
  | "settings"; //     Settings: Agent, Store, Plan, cookies, Pantry staples              (#5, #12)

export interface ScreenInfo {
  id: ScreenId;
  /** The app bar title. */
  title: string;
  /** In the top navigation (the rest are reached from a flow). */
  inNav: boolean;
  /** Shown on the Phone companion. */
  onPhone: boolean;
  /** The ticket that builds it. */
  ticket: number;
}

export const SCREENS: readonly ScreenInfo[] = [
  { id: "welcome", title: "Welcome", inNav: false, onPhone: false, ticket: 5 },
  { id: "agent", title: "Choose your AI", inNav: false, onPhone: false, ticket: 5 },
  { id: "instacart", title: "Connect Instacart", inNav: false, onPhone: false, ticket: 5 },
  { id: "store", title: "Pick your store", inNav: false, onPhone: false, ticket: 5 },
  { id: "plan", title: "Your plan", inNav: true, onPhone: false, ticket: 8 },
  { id: "menu", title: "Menu", inNav: true, onPhone: true, ticket: 8 },
  { id: "recipe", title: "Recipe", inNav: false, onPhone: true, ticket: 9 },
  { id: "cook", title: "Cook mode", inNav: false, onPhone: true, ticket: 9 },
  { id: "box", title: "Your box", inNav: true, onPhone: true, ticket: 7 },
  { id: "order", title: "Order", inNav: false, onPhone: false, ticket: 10 },
  { id: "past-weeks", title: "Past weeks", inNav: true, onPhone: false, ticket: 11 },
  { id: "cookbook", title: "Cookbook", inNav: true, onPhone: false, ticket: 108 },
  { id: "video-import", title: "Video import", inNav: true, onPhone: false, ticket: 12 },
  { id: "phone", title: "Open on your phone", inNav: true, onPhone: false, ticket: 13 },
  { id: "settings", title: "Settings", inNav: true, onPhone: false, ticket: 5 },
];

/** Where a screen is, with its parameters. Hash URLs: see src/lib/router.ts. */
export type Route =
  | { screen: "welcome" }
  | { screen: "agent" }
  | { screen: "instacart" }
  | { screen: "store" }
  | { screen: "plan" }
  | { screen: "menu"; week?: WeekId }
  | { screen: "recipe"; id: RecipeId; week?: WeekId }
  | { screen: "cook"; id: RecipeId; week?: WeekId }
  | { screen: "box"; week?: WeekId }
  | { screen: "order"; week?: WeekId }
  | { screen: "past-weeks" }
  | { screen: "cookbook" }
  | { screen: "video-import" }
  | { screen: "phone" }
  | { screen: "settings" };

// ---------------------------------------------------------------- 2. Data types

/** A Recipe's id, e.g. "r_7f3a". */
export type RecipeId = string;
/** An ISO week, e.g. "2026-W49". */
export type WeekId = string;
/** RFC 3339, e.g. "2026-11-30T18:04:00Z". */
export type Timestamp = string;

// ----- Plan

/** Meal-kit-style plan preferences (the Plan picker's cards). Up to 6 can be combined. */
export type Preference =
  | "meat_and_veggies"
  | "veggie"
  | "family_friendly"
  | "fit_and_wholesome"
  | "quick_and_easy"
  | "pescatarian"
  | "calorie_smart"
  | "high_protein"
  | "carb_smart"
  | "mediterranean";

export const PREFERENCES: readonly { id: Preference; label: string; blurb: string }[] = [
  { id: "meat_and_veggies", label: "Meat & Vegetables", blurb: "Hearty proteins with plenty of vegetables" },
  { id: "veggie", label: "Veggie", blurb: "Meat-free dishes, full of flavor" },
  { id: "family_friendly", label: "Family Favorites", blurb: "Kid-tested, crowd-pleasing dinners" },
  { id: "fit_and_wholesome", label: "Balanced", blurb: "Nutrient-rich, well-rounded plates" },
  { id: "quick_and_easy", label: "Quick", blurb: "On the table in 30 minutes or less" },
  { id: "pescatarian", label: "Pescatarian", blurb: "Fish, seafood and vegetables" },
  { id: "calorie_smart", label: "Lighter", blurb: "Around 650 calories or less per serving" },
  { id: "high_protein", label: "High Protein", blurb: "Protein-packed for active weeks" },
  { id: "carb_smart", label: "Low Carb", blurb: "Lighter on carbs, big on taste" },
  { id: "mediterranean", label: "Mediterranean", blurb: "Olive oil, herbs, grains and greens" },
];

/** The nine major US food allergens. */
export type Allergen = "milk" | "eggs" | "fish" | "shellfish" | "tree_nuts" | "peanuts" | "wheat" | "soy" | "sesame";

export const ALLERGENS: readonly { id: Allergen; label: string }[] = [
  { id: "milk", label: "Milk" },
  { id: "eggs", label: "Eggs" },
  { id: "fish", label: "Fish" },
  { id: "shellfish", label: "Shellfish" },
  { id: "tree_nuts", label: "Tree nuts" },
  { id: "peanuts", label: "Peanuts" },
  { id: "wheat", label: "Wheat" },
  { id: "soy", label: "Soy" },
  { id: "sesame", label: "Sesame" },
];

/** Servings per recipe. */
export type People = 2 | 3 | 4 | 6;
export const PEOPLE: readonly People[] = [2, 3, 4, 6];
export const RECIPES_PER_WEEK: readonly number[] = [2, 3, 4, 5, 6];

/** What the person picks before the Menu. */
export interface Plan {
  /** 1 to 6, in the order picked. */
  preferences: Preference[];
  people: People;
  /** 2 to 6. */
  recipesPerWeek: number;
  /** Allergens the Agent must never use. */
  avoidAllergens: Allergen[];
  /** Dislikes and diet rules in the person's words ("cilantro", "pork"). */
  avoidIngredients: string[];
  /** Anything else for the Agent. May be "". */
  notes: string;
  /** How the person eats; null when they haven't said (Plans saved before it load as null). */
  diet: Diet | null;
  /** Cuisines, proteins and dish types liked (favoured on the Menu) or disliked (never served). */
  tastes: Tastes;
  /** Up to 3 Goals, in the order picked; [] when skipped (Plans saved before them load with []). */
  goals: Goal[];
  /** Up to 3 Nutrition goals, in the order picked; [] when skipped. Menu cards wear a badge for each one met. */
  nutritionGoals: NutritionGoal[];
}

// ----- Goals (ticket #106)

/** The most goals, and the most nutrition goals, a Plan takes (the core rejects more). */
export const MAX_GOALS = 3;

/** What the person wants from their dinners (the goals step, HelloFork's own list). */
export type Goal = "eat_healthier" | "save_money" | "save_time" | "try_new_cuisines" | "cook_as_a_family" | "waste_less_food";

/** Each goal's words, and how it shapes the Menu (the reassurance screen; the core's Menu prompt says the same to the
 *  Agent). */
export const GOALS: readonly { id: Goal; label: string; blurb: string; shapes: string }[] = [
  { id: "eat_healthier", label: "Eat healthier", blurb: "More vegetables, whole grains and lean proteins", shapes: "Your Agent leans on vegetables, whole grains and lean proteins, with lighter sauces." },
  { id: "save_money", label: "Save money", blurb: "Cheaper ingredients, fewer premium cuts", shapes: "Your Agent builds cards on cheaper ingredients like chicken thighs, beans, eggs and rice." },
  { id: "save_time", label: "Save time", blurb: "Quick, one-pan dinners", shapes: "More dinners in 25 minutes or less, one-pan dishes and less chopping." },
  { id: "try_new_cuisines", label: "Try new cuisines", blurb: "A wider spread of flavors", shapes: "A wider spread of cuisines each week, with a few dishes you may not have cooked before." },
  { id: "cook_as_a_family", label: "Cook as a family", blurb: "Kid-friendly, with jobs for helpers", shapes: "Kid-friendly dishes with simple steps others at home can help with." },
  { id: "waste_less_food", label: "Waste less food", blurb: "Fresh ingredients shared across recipes", shapes: "Fresh ingredients shared across the week's recipes, so little is left over." },
];

/** A nutrition target with a fixed per-serving threshold in the core (`hellofork_core::goals`). */
export type NutritionGoal = "high_protein" | "calorie_smart" | "lower_carb" | "high_fiber" | "lower_sodium";

/** Each nutrition goal's words, its threshold in words (the core holds the numbers) and its badge's icon (a name
 *  from src/assets/icons). */
export const NUTRITION_GOALS: readonly { id: NutritionGoal; label: string; blurb: string; icon: string }[] = [
  { id: "high_protein", label: "High protein", blurb: "30 g or more protein per serving", icon: "meat" },
  { id: "calorie_smart", label: "Calorie smart", blurb: "650 calories or less per serving", icon: "leafy_greens" },
  { id: "lower_carb", label: "Lower carb", blurb: "Carbs under 45% of the calories", icon: "salad" },
  { id: "high_fiber", label: "High fiber", blurb: "10 g or more fiber per serving", icon: "beans" },
  { id: "lower_sodium", label: "Lower sodium", blurb: "766 mg or less sodium per serving", icon: "herbs" },
];

/** A badge on a Menu card: one of the Plan's nutrition goals its written Recipe meets. */
export interface GoalBadge {
  goal: NutritionGoal;
  /** The words with the per-serving figure: "High protein · 38 g". */
  text: string;
}

/** How the person eats: one choice, picking another replaces it. Decides which proteins the Plan offers. */
export type Diet = "everything" | "flexitarian" | "pescatarian" | "vegetarian";

export const DIETS: readonly { id: Diet; label: string; blurb: string }[] = [
  { id: "everything", label: "I eat everything", blurb: "Meat, fish and vegetarian dishes" },
  { id: "flexitarian", label: "Flexitarian", blurb: "Mostly vegetarian, meat or fish now and then" },
  { id: "pescatarian", label: "Pescatarian", blurb: "Fish and seafood, no meat" },
  { id: "vegetarian", label: "Vegetarian", blurb: "No meat, no fish" },
];

export type Cuisine = "american" | "mexican" | "italian" | "mediterranean" | "middle_eastern" | "indian" | "chinese" | "japanese" | "korean" | "thai";

export const CUISINES: readonly { id: Cuisine; label: string }[] = [
  { id: "american", label: "American" },
  { id: "mexican", label: "Mexican" },
  { id: "italian", label: "Italian" },
  { id: "mediterranean", label: "Mediterranean" },
  { id: "middle_eastern", label: "Middle Eastern" },
  { id: "indian", label: "Indian" },
  { id: "chinese", label: "Chinese" },
  { id: "japanese", label: "Japanese" },
  { id: "korean", label: "Korean" },
  { id: "thai", label: "Thai" },
];

export type Protein = "chicken" | "turkey" | "beef" | "pork" | "lamb" | "fish" | "shellfish" | "tofu" | "tempeh" | "beans_and_lentils";

/** `plant`: the only proteins a vegetarian Plan offers. */
export const PROTEINS: readonly { id: Protein; label: string; plant: boolean }[] = [
  { id: "chicken", label: "Chicken", plant: false },
  { id: "turkey", label: "Turkey", plant: false },
  { id: "beef", label: "Beef", plant: false },
  { id: "pork", label: "Pork", plant: false },
  { id: "lamb", label: "Lamb", plant: false },
  { id: "fish", label: "Fish", plant: false },
  { id: "shellfish", label: "Shellfish", plant: false },
  { id: "tofu", label: "Tofu", plant: true },
  { id: "tempeh", label: "Tempeh", plant: true },
  { id: "beans_and_lentils", label: "Beans & lentils", plant: true },
];

/** The protein options a diet offers (mirrors the core's `Diet::proteins`, which rejects any other). */
export function proteinsFor(diet: Diet | null): Protein[] {
  return PROTEINS.filter((p) => {
    if (diet === "vegetarian") return p.plant;
    if (diet === "pescatarian") return p.plant || p.id === "fish" || p.id === "shellfish";
    return true;
  }).map((p) => p.id);
}

export type DishType =
  | "bowls"
  | "pasta"
  | "tacos_and_wraps"
  | "curries"
  | "stir_fries"
  | "soups_and_stews"
  | "salads"
  | "burgers_and_sandwiches"
  | "pizza_and_flatbreads"
  | "sheet_pan_dinners";

export const DISH_TYPES: readonly { id: DishType; label: string }[] = [
  { id: "bowls", label: "Bowls" },
  { id: "pasta", label: "Pasta" },
  { id: "tacos_and_wraps", label: "Tacos & wraps" },
  { id: "curries", label: "Curries" },
  { id: "stir_fries", label: "Stir-fries" },
  { id: "soups_and_stews", label: "Soups & stews" },
  { id: "salads", label: "Salads" },
  { id: "burgers_and_sandwiches", label: "Burgers & sandwiches" },
  { id: "pizza_and_flatbreads", label: "Pizza & flatbreads" },
  { id: "sheet_pan_dinners", label: "Sheet-pan dinners" },
];

/** One option on the Plan's like / dislike lists. */
export type Taste = { kind: "cuisine"; option: Cuisine } | { kind: "protein"; option: Protein } | { kind: "dish_type"; option: DishType };

/** A taste is on one list at most, once (the core rejects the Plan otherwise). */
export interface Tastes {
  likes: Taste[];
  dislikes: Taste[];
}

// ----- Recipe (a meal-kit service's shape, US units)

/** US kitchen units. `count` is whole items; `to_taste` has no amount. */
export type Unit = "g" | "oz" | "lb" | "ml" | "fl_oz" | "cup" | "tbsp" | "tsp" | "count" | "clove" | "can" | "pinch" | "to_taste";

export const UNIT_LABEL: Record<Unit, string> = {
  g: "g",
  oz: "oz",
  lb: "lb",
  ml: "ml",
  fl_oz: "fl oz",
  cup: "cup",
  tbsp: "tbsp",
  tsp: "tsp",
  count: "",
  clove: "clove",
  can: "can",
  pinch: "pinch",
  to_taste: "to taste",
};

export type Difficulty = "easy" | "medium" | "hard";

/** One ingredient line, for the Recipe's `baseServings`. */
export interface Ingredient {
  /** Unique within the Recipe ("i1"); steps point at it. */
  id: string;
  name: string;
  /** null only with `to_taste`. */
  amount: number | null;
  unit: Unit;
  /** A Pantry item: shown, left out of the Order unless moved. */
  pantry: boolean;
  /** "finely chopped", "about 12 oz". */
  note: string | null;
  /** The major allergens this ingredient contains ("Soy sauce": soy, wheat), each also in the Recipe's
   *  `allergens`. The core always sends it (empty when none); optional here for Ingredients built before ticket #59. */
  contains?: Allergen[];
}

/** Per serving. Energy in kcal, cholesterol and sodium in mg, the rest in grams. */
export interface Nutrition {
  energyKcal: number;
  fatG: number;
  saturatedFatG: number;
  carbohydrateG: number;
  sugarG: number;
  dietaryFiberG: number;
  proteinG: number;
  cholesterolMg: number;
  sodiumMg: number;
}

/** Where one per-serving Nutrition figure comes from (ticket #105): HelloFork's own calculation from the
 *  ingredients and the bundled USDA table, or the Agent's estimate (an ingredient the table doesn't know). */
export type NutrientSource = "hellofork" | "agent";

/** Nutrition's source, nutrient by nutrient. */
export type NutritionSources = Record<keyof Nutrition, NutrientSource>;

export interface Step {
  /** 1, 2, 3... */
  index: number;
  /** A short title ("Cook the rice"), shown above the text; null or absent in Recipes saved before ticket #59. */
  title?: string | null;
  /** Plain text, no markdown. */
  text: string;
  /** The ingredients this step uses (`Ingredient.id`), for cook mode. */
  ingredientIds: string[];
  /** A timer cook mode offers for this step. */
  timerMinutes: number | null;
  // ----- ticket #148
  /** The step's picture, worked out by the core on each read; absent or null when the step names neither a tool nor
   *  a known ingredient. Set by the core, never part of what the Agent returns. */
  picture?: StepPicture | null;
  // ----- end ticket #148
}

// ----- ticket #148: Step pictures
/** A Step's picture (ticket #148), drawn on screen from bundled icons (src/assets/icons): the core decides it from
 *  the step's title, text and `ingredientIds`, with no Agent call, so the same Step always draws the same picture.
 *  - "tool": the tool the step names, drawn largest ("frying_pan", "pot", "oven", "cutting_board", "bowl", "whisk",
 *    "grill", "stir_fry" as the shallow pan), a small `mark` for the action on its corner ("knife", "fire", "steam",
 *    "timer", "spoon"), and up to 3 of the step's own ingredients' icons, proteins first, flavours last;
 *  - "ingredients": a step that names ingredients but no tool ("Season to taste"), 1 to 3 icons;
 *  - "dish": a "Serve" or "Plate" step, drawn as the Recipe's own Dish picture. */
export type StepPicture =
  | { kind: "tool"; tool: string; mark: string | null; ingredients: string[] }
  | { kind: "ingredients"; ingredients: string[] }
  | { kind: "dish" };
// ----- end ticket #148

/** "demo" is Demo mode (ticket #94): no CLI, answers from the bundled demo recipe set, never Instacart. */
export type AgentKind = "claude" | "codex" | "gemini" | "demo";

/** Who wrote a Recipe. */
export type Origin = { kind: "agent"; agent: AgentKind } | { kind: "video_import"; agent: AgentKind; sourceUrl: string };

/** A dish's picture (ticket #104), drawn on screen as an SVG card: the core works it out from the Recipe's title,
 *  subtitle and main protein, and from its main ingredients when those words name no food, so the same Recipe always
 *  draws the same picture, and no photo or network call is involved. A card whose Recipe is written holds that
 *  Recipe's picture. */
export interface DishPicture {
  /** Up to 4 icon names from the bundled set (src/assets/icons), biggest first: the dish the title names, the main
   *  protein, then sides and flavours, each a food the recipe names. ["plate"] only when nothing it names is known. */
  icons: string[];
  /** The card's background, "#rrggbb": a light tint of the first ingredient's colour. */
  background: string;
  /** The plate rim, "#rrggbb": the second ingredient's colour. */
  accent: string;
  /** How far the arrangement turns, in degrees (0-359), from a hash of the title and subtitle. */
  turn: number;
}

/** What the Agent returns when it writes a Recipe (JSON Schema: `hellofork-dev schema RecipeDraft`). */
export interface RecipeDraft {
  title: string;
  /** The headline: "with Roasted Broccoli & Jasmine Rice". */
  subtitle: string;
  description: string;
  totalMinutes: number;
  prepMinutes: number;
  difficulty: Difficulty;
  /** Display tags: "Quick", "Kid Friendly". */
  tags: string[];
  /** The Plan preferences it fits (Menu filters). */
  preferences: Preference[];
  /** "chicken", "salmon", "tofu"... */
  mainProtein: string;
  allergens: Allergen[];
  utensils: string[];
  /** The servings the amounts are for (usually 2). */
  baseServings: number;
  ingredients: Ingredient[];
  nutrition: Nutrition;
  steps: Step[];
}

/** A full Recipe. */
export interface Recipe extends RecipeDraft {
  id: RecipeId;
  /** Which `nutrition` figures are HelloFork's and which the Agent's (ticket #105). The core always sends it;
   *  optional here for Recipes built before. Never part of what the Agent returns. */
  nutritionSources?: NutritionSources;
  /** The Agent's own per-serving figures, kept by the core as the fallback. */
  agentNutrition?: Nutrition | null;
  // ----- ticket #125
  /** True when HelloFork's sodium counts ¼ tsp of table salt per serving for a salt line with no amount ("salt, to
   *  taste"); absent otherwise. Set by the core, never part of what the Agent returns. */
  saltAssumed?: boolean;
  // ----- end ticket #125
  /** The same picture as its Menu card (worked out by the core on each read). */
  picture: DishPicture;
  /** Each ingredient's icon by `Ingredient.id`: a name from src/assets/icons, "jar" when the core's table doesn't
   *  know the ingredient (worked out by the core on each read). */
  ingredientIcons: Record<string, string>;
  /** What to tell the person before they cook it, in whole sentences: what it contains that they avoid, and to check
   *  the label of a gluten-free product when they avoid wheat. Worked out by the core from the Plan on each read;
   *  absent when there is nothing to say. */
  warnings?: string[];
  origin: Origin;
  createdAt: Timestamp;
}

/** A Recipe with amounts scaled for `people`. */
export interface ScaledRecipe extends Recipe {
  people: number;
  /** people / baseServings. */
  factor: number;
}

// ----- Menu

export type WeekKind = "past" | "current" | "upcoming";
/** empty: none yet (`writeMenu` starts one); writing: cards arriving; ready: all cards in. */
export type MenuStatus = "empty" | "writing" | "ready" | "failed";
/** The full Recipe behind a card: card = queued, then writing, ready or failed. */
export type RecipeStatus = "card" | "writing" | "ready" | "failed";
/** A card's label, derived by the core from the card's data each time a Menu is read; at most one per card. */
export type CardLabel = "cooked_before" | "from_video" | "quick" | "high_protein" | "light";

/** Each card label's words and its one-line explanation (HelloFork's own). */
export const CARD_LABELS: Readonly<Record<CardLabel, { label: string; why: string }>> = {
  cooked_before: { label: "Cooked before", why: "You marked this one as cooked in an earlier week." },
  from_video: { label: "From a video", why: "Your Agent wrote this recipe from a video you shared." },
  quick: { label: "Fast", why: "From start to plate in 25 minutes or less." },
  high_protein: { label: "Protein-packed", why: "Your Agent wrote it for the High Protein preference." },
  light: { label: "Light", why: "650 calories or less per serving." },
};

export interface WeekSummary {
  id: WeekId;
  /** Monday "2026-11-30". */
  startDate: string;
  /** Sunday "2026-12-06". */
  endDate: string;
  /** "Nov 30 – Dec 6". */
  label: string;
  kind: WeekKind;
  menuStatus: MenuStatus;
  picks: number;
  cooked: number;
  /** Ordered: the person said they placed this week's Order on Instacart (`MenuAdapter.markOrdered`). Never
   *  inferred from an Order run: HelloFork can't see Instacart's checkout. Same as `orderedAt !== null`. */
  ordered: boolean;
  /** When the person marked the week Ordered; null while it isn't. */
  orderedAt: Timestamp | null;
}

/** A card in the Menu grid. Its full Recipe (same id) comes from `RecipeAdapter.get` once written. */
export interface RecipeCard {
  id: RecipeId;
  title: string;
  subtitle: string;
  totalMinutes: number;
  /** Per serving. */
  calories: number;
  difficulty: Difficulty;
  tags: string[];
  preferences: Preference[];
  mainProtein: string;
  /** The card's label, or null (derived by the core when the Menu is read). */
  label: CardLabel | null;
  /** Its written Recipe's picture, else drawn from the card's title, subtitle and main protein (by the core). */
  picture: DishPicture;
  /** The nutrition goals its written Recipe meets, from the core's own nutrition; [] until the Recipe is written.
   *  On a Menu, only the Plan's nutrition goals, in the Plan's order; elsewhere (Past weeks) every goal it meets. */
  badges: GoalBadge[];
  recipeStatus: RecipeStatus;
  origin: Origin;
  /** Marked as cooked in this card's week. */
  cooked: boolean;
  /** Ticket #107: what one serving probably costs, from the core's bundled public prices; null until its
   *  Recipe is written, or when nothing in it can be priced. Always shown as an estimate. */
  priceEstimate: PriceEstimate | null;
}

// ---- Price estimates (ticket #107) ----

/** A Recipe's Price estimate: worked out by the core from public US average prices (BLS, USDA ERS), never
 *  read from Instacart. Pantry items are left out. Screens always call it an estimate. */
export interface PriceEstimate {
  /** US dollars per serving, to the cent. */
  perServingUsd: number;
  /** Something HelloFork can't price is left out: screens say "partial estimate". */
  partial: boolean;
}

/** A week's Price estimate: the Box's (whole packages of its Order lines), or a Plan's typical week. */
export interface WeekPriceEstimate {
  /** US dollars for the week, to the cent. */
  totalUsd: number;
  /** `totalUsd` ÷ (people × recipes), to the cent. */
  perServingUsd: number;
  /** Something HelloFork can't price is left out: screens say "partial estimate". */
  partial: boolean;
}

/** What the Agent returns for one Menu card (JSON Schema: `hellofork-dev schema MenuDraft`). */
export interface RecipeCardDraft {
  title: string;
  subtitle: string;
  totalMinutes: number;
  calories: number;
  difficulty: Difficulty;
  tags: string[];
  preferences: Preference[];
  mainProtein: string;
}

export interface MenuDraft {
  cards: RecipeCardDraft[];
}

/** One week's Menu. While `status` is "writing", poll `MenuAdapter.getMenu`: `cards` grows as they arrive. */
export interface Menu {
  week: WeekId;
  status: MenuStatus;
  cards: RecipeCard[];
  /** Picked card ids, at most `pickLimit`. */
  picks: RecipeId[];
  /** The Plan's recipes per week. */
  pickLimit: number;
  /** The job writing it, while it runs. */
  jobId: string | null;
  /** Why it failed, in words for the person (status "failed" only): kept across reloads, and set even when the
   * job failed before the first poll (Agent not installed). */
  error: string | null;
  /** Every card id in the order "Pick for me" takes them: the Plan's preferences in order, then any card. */
  suggestedPicks: RecipeId[];
  /** A word about the Menu, shown above the cards, or null: in Demo mode, when fewer demo recipes fit the Plan
   * than a Menu offers, how many did and what to do about it. */
  note: string | null;
}

/** What "Add to my Box" did: `picked` (also when it already was) or `full` (the week's Box already holds the
 * Plan's recipes per week; nothing changed). */
export type AddToBoxOutcome = "picked" | "full";

/** The answer to videoImport.addToBox: what happened and the week's Menu after it (unchanged when `full`). */
export interface AddToBox {
  outcome: AddToBoxOutcome;
  menu: Menu;
}

/** An earlier week: picks (with `cooked`) and its Order. */
export interface PastWeek {
  week: WeekSummary;
  picks: RecipeCard[];
  order: OrderResult | null;
}

// ----- Cookbook and Ratings (ticket #108)

/** How a Recipe got into the Cookbook: the person saved it, or it came from a Video import. */
export type CookbookSource = "saved" | "imported";

/** A Rating: the person's 1 to 5 stars for a Recipe. */
export type Stars = 1 | 2 | 3 | 4 | 5;
export const STARS: readonly Stars[] = [1, 2, 3, 4, 5];

/** One Recipe's place in the Cookbook and its Rating (cookbook.get, and the answer to save, unsave and rate). */
export interface CookbookStatus {
  recipeId: RecipeId;
  /** How it got into the Cookbook; null while it isn't in it. */
  source: CookbookSource | null;
  /** When it got into the Cookbook; null while it isn't in it. */
  savedAt: Timestamp | null;
  /** 1 to 5 stars; null before the person rates it. */
  rating: Stars | null;
}

/** One Recipe on the Cookbook screen. */
export interface CookbookEntry {
  /** The newest card stored for the Recipe (cooked mark cleared), or one built from the Recipe itself; its
   *  `recipeStatus` says whether the full Recipe is written yet. */
  card: RecipeCard;
  source: CookbookSource;
  savedAt: Timestamp;
  rating: Stars | null;
}

// ----- Store, Box, Order

export type StoreSource = "instacart" | "typed";

/** The Instacart retailer that fills the cart. */
export interface Store {
  id: string;
  name: string;
  logoUrl: string | null;
  source: StoreSource;
}

/** One Box line: an ingredient merged across the picked Recipes, scaled to the Plan's people.
 *  A Pantry item is a line with `pantry: true`; Order lines are the others. */
export interface BoxLine {
  /** Stable within the week. */
  id: string;
  name: string;
  /** The line's icon from src/assets/icons, worked out by the core from `name` ("jar" when it doesn't know it). */
  icon: string;
  amount: number | null;
  unit: Unit;
  recipeIds: RecipeId[];
  pantry: boolean;
  /** The person moved it between Pantry and the Order. */
  pantrySetByYou: boolean;
  /** Ticked on the Box checklist. */
  checked: boolean;
  /** What Order searches Instacart for. */
  searchPhrase: string;
  /** How many products to add. */
  count: number;
  /** The amount to check by hand ("1.5 lb"), or null. */
  needs: string | null;
  /** Ticket #107: whole packages of this line at public average prices (US dollars, an estimate), or null
   *  when HelloFork can't price it. Set on Pantry lines too, so moving one to the Order adds it. */
  priceUsd: number | null;
}

/** The week's Box. */
export interface Box {
  week: WeekId;
  people: number;
  recipeIds: RecipeId[];
  lines: BoxLine[];
  /** Ticket #107: the Order lines' total and per serving, an estimate; null when none can be priced. */
  priceEstimate: WeekPriceEstimate | null;
}

/** The answer when the Instacart cart already has items. */
export type CartAnswer = "empty_cart" | "keep_items" | "cancel";

export interface CartQuestion {
  itemCount: number;
  /** Up to 10 item names. */
  items: string[];
}

export interface Product {
  name: string;
  /** "12 ct". */
  size: string | null;
}

export interface AddedLine {
  lineId: string;
  searchPhrase: string;
  count: number;
  product: Product | null;
}

export interface MissedLine {
  lineId: string;
  searchPhrase: string;
  /** Instacart search link, to add it by hand. */
  searchUrl: string;
}

/** What an Order did (the Agent's report). HelloFork never checks out or pays. */
export interface OrderResult {
  id: string;
  week: WeekId;
  store: Store;
  agent: AgentKind;
  added: AddedLine[];
  notFound: MissedLine[];
  alreadyInCart: MissedLine[];
  cartEmptied: boolean;
  /** false when the Agent stopped partway. */
  complete: boolean;
  /** Where the person reviews and pays on Instacart: the cart tool's checkout link when it was an https instacart.com
   * link, else the Store's Instacart page. Always set by the core (null only in a result saved before #101, which
   * `order.getResult` fills in on read). */
  checkoutUrl: string | null;
  finishedAt: Timestamp;
}

export interface StoreListItem {
  lineId: string;
  name: string;
  /** "2 count", "1.5 lb". */
  quantityLabel: string;
  searchPhrase: string;
  searchUrl: string;
}

/** Order for an Agent without Instacart reach: one Instacart search link per Order line. */
export interface StoreList {
  week: WeekId;
  store: Store | null;
  items: StoreListItem[];
}

// ----- Agent

export interface AgentStatus {
  kind: AgentKind;
  /** "Claude Code". */
  label: string;
  installed: boolean;
  version: string | null;
  path: string | null;
  /** null when not installed or not checked. */
  signedIn: boolean | null;
  /** The official install command. */
  installCommand: string;
  installUrl: string;
  signInCommand: string | null;
  signInUrl: string | null;
}

export type AgentActionKind = "install" | "sign_in";

/** What install / sign-in did: ran the official command in a visible terminal, or opened the official page. */
export interface AgentAction {
  kind: AgentKind;
  action: AgentActionKind;
  ran: boolean;
  command: string | null;
  url: string | null;
  /** What to tell the person next. */
  message: string;
}

export type InstacartReach = "full_cart_fill" | "list_only";

export interface ConnectorSetup {
  url: string;
  steps: string[];
}

/** agent.listStores' answer: the grocers listed and the ZIP code of the Instacart delivery address they deliver to
 * (null when the Agent's tool didn't show it). The claude.ai tool lists stores for the account's default address. */
export interface StoreListing {
  stores: Store[];
  addressPostalCode: string | null;
}

export interface ReachCheck {
  agent: AgentKind;
  reach: InstacartReach;
  detail: string;
  /** How to get full cart fill, when list only and the Agent can be connected (Claude). */
  setup: ConnectorSetup | null;
  checkedAt: Timestamp;
}

// ----- Settings

export type CookieBrowser = "chrome" | "safari" | "firefox" | "edge" | "brave";

/** Stored locally. */
export interface Settings {
  agent: AgentKind | null;
  reach: ReachCheck | null;
  store: Store | null;
  /** US ZIP code, for the Store list. */
  postalCode: string | null;
  /** Opt-in: yt-dlp reads this browser's cookies (Instagram). null = off. */
  cookieBrowser: CookieBrowser | null;
  /** Pantry staples: left out of the Order by default. */
  staples: string[];
  /** The Pantry staples Settings start with, from the core (read only; "Reset to defaults" saves them as `staples`). */
  defaultStaples: string[];
  onboarded: boolean;
}

/** Only the fields present change; null clears. */
export type SettingsPatch = Partial<Pick<Settings, "agent" | "reach" | "store" | "postalCode" | "cookieBrowser" | "staples" | "onboarded">>;

// ----- Phone companion

export interface Companion {
  running: boolean;
  /** The URL the QR code encodes, with the pairing token. */
  url: string | null;
  token: string | null;
  /** The QR code as an SVG document. */
  qrSvg: string | null;
  /** The local network address it listens on ("192.168.1.20"). */
  address: string | null;
  /** The addresses it can listen on, best first (Wi-Fi or Ethernet before a VPN's); with several, the Phone screen
   *  lets the person pick one (`start(address)`). Empty when it isn't running. */
  addresses: string[];
}

// ----- Jobs (long-running work)

export type JobKind = "menu" | "recipe" | "swap" | "video_import" | "order";

/** Video import: queued → downloading → reading → writing → done | no_recipe | failed.
 *  Order: queued → checking_cart → (waiting_for_you) → filling_cart → done | failed | cancelled. */
export type JobStatus =
  | "queued"
  | "downloading"
  | "reading"
  | "writing"
  | "checking_cart"
  | "waiting_for_you"
  | "filling_cart"
  | "done"
  | "no_recipe"
  | "failed"
  | "cancelled";

export const FINAL_JOB_STATUSES: readonly JobStatus[] = ["done", "no_recipe", "failed", "cancelled"];

export interface Job {
  id: string;
  kind: JobKind;
  status: JobStatus;
  /** Plain words for the progress UI ("Picking the key frames", "Adding 9 of 14 items"). */
  stepLabel: string;
  progress: { done: number; total: number } | null;
  week: WeekId | null;
  /** The Recipe written or imported. */
  recipeId: RecipeId | null;
  /** The OrderResult id, once done. */
  orderId: string | null;
  /** The link a Video import started from. */
  sourceUrl: string | null;
  /** Set while `waiting_for_you`: answer with `OrderAdapter.answer`. */
  question: CartQuestion | null;
  /** Why it failed, or why there is no recipe. */
  error: string | null;
  createdAt: Timestamp;
  updatedAt: Timestamp;
}

// ----- Errors

export type ErrorCode =
  | "not_built_yet"
  | "unknown_method"
  | "invalid_args"
  | "not_found"
  | "invalid"
  | "agent_not_installed"
  | "agent_not_signed_in"
  | "agent_failed"
  | "upstream"
  | "unauthorized"
  | "internal";

/** Every adapter method rejects with this. */
export class CoreError extends Error {
  readonly code: ErrorCode;
  constructor(code: ErrorCode, message: string) {
    super(message);
    this.name = "CoreError";
    this.code = code;
  }
}

// ---------------------------------------------------------------- 3. Adapters

/** Agent: detection, install and sign-in (official flows only), Instacart reach, Store list. Ticket #5. */
export interface AgentAdapter {
  /** agent.detectAll: Claude Code, Codex CLI and Gemini CLI. */
  detectAll(): Promise<AgentStatus[]>;
  /** agent.detect */
  detect(kind: AgentKind): Promise<AgentStatus>;
  /** agent.install: runs the official install in a visible terminal, or opens the official page. */
  install(kind: AgentKind): Promise<AgentAction>;
  /** agent.signIn: the Agent's own sign-in flow; HelloFork never sees credentials. */
  signIn(kind: AgentKind): Promise<AgentAction>;
  /** agent.checkInstacart */
  checkInstacart(kind: AgentKind): Promise<ReachCheck>;
  /** agent.listStores: Instacart grocers for the person, via the Agent (refused when `postalCode` isn't 5 digits). */
  listStores(kind: AgentKind, postalCode: string): Promise<StoreListing>;
}

/** Plan/Menu: the Plan, weeks, Menus, picks, swaps, Past weeks. Tickets #3, #8, #11. */
export interface MenuAdapter {
  /** menu.getPlan: null before the Plan picker. */
  getPlan(): Promise<Plan | null>;
  /** menu.savePlan */
  savePlan(plan: Plan): Promise<Plan>;
  /** menu.listWeeks: this week and the next two. */
  listWeeks(): Promise<WeekSummary[]>;
  /** menu.getMenu: status "empty" when none yet; poll while "writing". */
  getMenu(week: WeekId): Promise<Menu>;
  /** menu.writeMenu: the Agent writes ~3x recipes-per-week cards, then the full Recipes (picked first). */
  writeMenu(week: WeekId): Promise<Job>;
  /** menu.setPicks: at most the Plan's recipes per week (else rejects with "invalid"). */
  setPicks(week: WeekId, picks: RecipeId[]): Promise<Menu>;
  /** menu.swapCard: the Agent writes a replacement card; the job's `recipeId` is the new card. */
  swapCard(week: WeekId, recipeId: RecipeId): Promise<Job>;
  /** menu.listPastWeeks: newest first. */
  listPastWeeks(): Promise<PastWeek[]>;
  /** menu.addToWeek: re-add an existing Recipe to a coming week, no Agent run. */
  addToWeek(recipeId: RecipeId, week: WeekId): Promise<Menu>;
  /** menu.markOrdered: the person marks the week Ordered, or takes the mark back (Past weeks' undo). An Ordered
   *  week shows in Past weeks. Ticket #112. */
  markOrdered(week: WeekId, ordered: boolean): Promise<WeekSummary>;
  /** menu.priceEstimate (ticket #107): a Plan's typical week as a Price estimate, for the Plan picker; null when
   *  the core can't price any recipe. Bundled public prices, no Agent. */
  priceEstimate(people: number, recipesPerWeek: number): Promise<WeekPriceEstimate | null>;
}

/** Recipe: full Recipes, scaling, cooked marks, cook mode's keep-awake. Tickets #3, #9. */
export interface RecipeAdapter {
  /** recipe.get: null while the card's Recipe is still being written. */
  get(id: RecipeId): Promise<Recipe | null>;
  /** recipe.write: write this card's Recipe now, ahead of the queue. */
  write(id: RecipeId): Promise<Job>;
  /** recipe.scale: amounts for 2/3/4/6 people, US units, kitchen rounding (the core scales). */
  scale(id: RecipeId, people: People): Promise<ScaledRecipe>;
  /** recipe.markCooked: returns the updated card. */
  markCooked(id: RecipeId, week: WeekId, cooked: boolean): Promise<RecipeCard>;
  /** recipe.keepAwake: keeps the computer awake in cook mode. Desktop only: on the phone, cook mode keeps the
   *  screen awake in the page (Wake Lock / NoSleep.js, ticket #13). */
  keepAwake(on: boolean): Promise<void>;
  /** recipe.rate: the person's 1-5 stars (Cook's end screen, the Recipe page, Past weeks), replacing an earlier
   *  Rating. New Menus never bring back a dish rated 1-2 (ticket #108). */
  rate(id: RecipeId, stars: Stars): Promise<CookbookStatus>;
  // ticket #109: Share and print
  /** recipe.shareText: the Recipe text for `people` (title, servings, ingredients scaled to the servings, steps).
   *  "Copy recipe" and "Share…" both carry it, so they match. */
  shareText(id: RecipeId, people: People): Promise<string>;
  // ticket #110
  /** recipe.similar: the Recipe page's "Similar recipes" row: up to 8 written Recipes the person already has (past
   *  Menus, the Cookbook, this week), most similar first (shared main ingredients without Pantry items, protein,
   *  dish type, cuisine, tags, cook time). Never the Recipe itself nor a dish rated 1-2; empty when nothing is
   *  similar. No Agent runs and nothing is written. */
  similar(id: RecipeId): Promise<RecipeCard[]>;
}

/** Box/Order: the Box, Pantry moves, checklist, the Order run and the Store list. Tickets #7, #10. */
export interface OrderAdapter {
  /** order.getBox */
  getBox(week: WeekId): Promise<Box>;
  /** order.setPantry: move a line between Pantry and the Order. */
  setPantry(week: WeekId, lineId: string, pantry: boolean): Promise<Box>;
  /** order.setChecked: the Box checklist. */
  setChecked(week: WeekId, lineId: string, checked: boolean): Promise<Box>;
  /** order.start: the Order press; the only cart write. Poll the job; it may wait for `answer`. */
  start(week: WeekId): Promise<Job>;
  /** order.answer: the reply to the job's cart question. Nothing is written before it. */
  answer(jobId: string, answer: CartAnswer): Promise<Job>;
  /** order.getResult: the week's last Order, or null. */
  getResult(week: WeekId): Promise<OrderResult | null>;
  /** order.storeList: list-only Agents; no Agent run. */
  storeList(week: WeekId): Promise<StoreList>;
}

/** Video import: link → Recipe on a week's Menu. Ticket #12. */
export interface VideoImportAdapter {
  /** videoImport.start: poll the job with `JobsAdapter.get`. */
  start(url: string, week: WeekId): Promise<Job>;
  /** videoImport.list: newest first. */
  list(): Promise<Job[]>;
  /** videoImport.addToBox: "Add to my Box" after an import. Puts the Recipe on the week's Menu and picks it, within
   *  the Plan's recipes per week. A full week answers `outcome: "full"` and changes nothing; ask again with
   *  `swapOut` (one of the week's picks) to swap it out. No Agent run, so it works in Demo too. */
  addToBox(recipeId: RecipeId, week: WeekId, swapOut: RecipeId | null): Promise<AddToBox>;
}

/** Cookbook: the Recipes the person keeps, on this computer only. Ticket #108. */
export interface CookbookAdapter {
  /** cookbook.list: every saved and imported Recipe, newest first. */
  list(): Promise<CookbookEntry[]>;
  /** cookbook.get: one Recipe's place in the Cookbook and its Rating. */
  get(recipeId: RecipeId): Promise<CookbookStatus>;
  /** cookbook.save: also a Menu card whose Recipe is still being written. */
  save(recipeId: RecipeId): Promise<CookbookStatus>;
  /** cookbook.unsave: saved or imported; the Rating stays. */
  unsave(recipeId: RecipeId): Promise<CookbookStatus>;
  /** cookbook.putOnWeek: puts the Recipe on the week's Menu and picks it, within the Plan's recipes per week, as
   *  Video import's "Add to my Box": a full week answers `full` and changes nothing; `swapOut` makes room. */
  putOnWeek(recipeId: RecipeId, week: WeekId, swapOut: RecipeId | null): Promise<AddToBox>;
}

/** Phone companion: LAN server with pairing token and QR code. Ticket #13. */
export interface PhoneAdapter {
  /** phone.start: on `address` (one of `Companion.addresses`) when given, else on the best one. */
  start(address?: string): Promise<Companion>;
  /** phone.stop */
  stop(): Promise<Companion>;
  /** phone.status */
  status(): Promise<Companion>;
}

/** Settings: stored locally. Tickets #3, #5, #12. */
export interface SettingsAdapter {
  /** settings.get */
  get(): Promise<Settings>;
  /** settings.update */
  update(patch: SettingsPatch): Promise<Settings>;
  /** settings.openExternal: opens a link in the person's browser (checkout, connector setup, search links). */
  openExternal(url: string): Promise<void>;
}

/** Jobs, shared by every long-running service. Poll about once a second until the status is final. */
export interface JobsAdapter {
  /** jobs.get */
  get(id: string): Promise<Job>;
}

// ticket #109: Share and print
/** The clipboard and the OS share sheet, for the Recipe text. Not a core service: on the desktop it is the shell's
 *  clipboard-manager and sharekit plugins, on the Phone companion the browser's own clipboard and share sheet.
 *  Nothing is sent to an outside service; the person picks where the text goes. */
export interface ShareAdapter {
  /** Puts the text on the clipboard ("Copy recipe"). */
  copy(text: string): Promise<void>;
  /** Opens the OS share sheet with the text ("Share…"). */
  share(text: string): Promise<void>;
  /** Whether this device has a share sheet to open; "Share…" is hidden when not. */
  canShare(): boolean;
}

/** Every adapter, as screens receive them (src/adapters/index.ts builds the real set; tests build fakes). */
export interface Adapters {
  agent: AgentAdapter;
  menu: MenuAdapter;
  recipe: RecipeAdapter;
  order: OrderAdapter;
  videoImport: VideoImportAdapter;
  phone: PhoneAdapter;
  settings: SettingsAdapter;
  jobs: JobsAdapter;
  cookbook: CookbookAdapter;
  /** ticket #109 */
  share: ShareAdapter;
}

// ---------------------------------------------------------------- 4. Core methods and transport

/** Every core API method. Same list as the Rust method table and src/data/fixtures/methods.json. */
export const CORE_METHODS = [
  "agent.detectAll",
  "agent.detect",
  "agent.install",
  "agent.signIn",
  "agent.checkInstacart",
  "agent.listStores",
  "settings.get",
  "settings.update",
  "settings.openExternal",
  "menu.getPlan",
  "menu.savePlan",
  "menu.listWeeks",
  "menu.getMenu",
  "menu.writeMenu",
  "menu.setPicks",
  "menu.swapCard",
  "menu.listPastWeeks",
  "menu.addToWeek",
  "menu.markOrdered",
  "menu.priceEstimate",
  "recipe.get",
  "recipe.write",
  "recipe.scale",
  "recipe.markCooked",
  "recipe.keepAwake",
  "order.getBox",
  "order.setPantry",
  "order.setChecked",
  "order.start",
  "order.answer",
  "order.getResult",
  "order.storeList",
  "videoImport.start",
  "videoImport.list",
  "videoImport.addToBox",
  "cookbook.list",
  "cookbook.get",
  "cookbook.save",
  "cookbook.unsave",
  "cookbook.putOnWeek",
  "recipe.rate",
  // ticket #109: Share and print
  "recipe.shareText",
  // ticket #110
  "recipe.similar",
  "phone.start",
  "phone.stop",
  "phone.status",
  "jobs.get",
] as const;

export type CoreMethod = (typeof CORE_METHODS)[number];

/** How a real adapter reaches the Rust core. Arguments are always one object of named parameters. */
export interface Transport {
  call<T>(method: CoreMethod, args?: Record<string, unknown>): Promise<T>;
}
