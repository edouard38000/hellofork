use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use std::collections::BTreeMap;

use super::{AgentKind, Allergen, DishPicture, Preference, RecipeId, StepPicture, Timestamp};

/// US kitchen units. `count` is a whole item ("2 count" bell peppers); `to_taste` has no amount.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    G,
    Oz,
    Lb,
    Ml,
    FlOz,
    Cup,
    Tbsp,
    Tsp,
    Count,
    Clove,
    Can,
    Pinch,
    ToTaste,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

/// One ingredient line, for the Recipe's `baseServings`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Ingredient {
    /// Unique within the Recipe ("i1", "i2"...); steps point at it.
    pub id: String,
    /// "Boneless skinless chicken breasts".
    pub name: String,
    /// `null` only with `to_taste`.
    pub amount: Option<f64>,
    pub unit: Unit,
    /// A Pantry item (salt, pepper, oil...): shown, but left out of the Order unless moved.
    pub pantry: bool,
    /// "finely chopped", "or 1 tsp dried".
    pub note: Option<String>,
    /// The major allergens this ingredient contains ("Soy sauce": soy, wheat), each also listed in the Recipe's
    /// `allergens`; empty when it contains none. Decided by the core from the name (`crate::allergens`); the
    /// Agent's list is kept only for a name the core's table doesn't fully know.
    #[serde(default)]
    pub contains: Vec<Allergen>,
}

/// Per serving. Energy in kcal, cholesterol and sodium in mg, the rest in grams.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Nutrition {
    pub energy_kcal: f64,
    pub fat_g: f64,
    pub saturated_fat_g: f64,
    pub carbohydrate_g: f64,
    pub sugar_g: f64,
    pub dietary_fiber_g: f64,
    pub protein_g: f64,
    pub cholesterol_mg: f64,
    pub sodium_mg: f64,
}

/// Where one per-serving nutrition figure comes from: HelloFork's own calculation from the ingredients and the
/// bundled USDA table, or the Agent's estimate (an ingredient the table doesn't know, or no USDA value).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum NutrientSource {
    #[serde(rename = "hellofork")]
    HelloFork,
    #[default]
    #[serde(rename = "agent")]
    Agent,
}

/// [`Nutrition`]'s source, nutrient by nutrient.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NutritionSources {
    pub energy_kcal: NutrientSource,
    pub fat_g: NutrientSource,
    pub saturated_fat_g: NutrientSource,
    pub carbohydrate_g: NutrientSource,
    pub sugar_g: NutrientSource,
    pub dietary_fiber_g: NutrientSource,
    pub protein_g: NutrientSource,
    pub cholesterol_mg: NutrientSource,
    pub sodium_mg: NutrientSource,
}

/// One numbered cooking step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// 1, 2, 3...
    pub index: u32,
    /// A short title of two to five words ("Cook the rice"), shown above the text. `None` in Recipes saved
    /// before ticket #59.
    #[serde(default)]
    pub title: Option<String>,
    /// Plain text, no markdown; name the ingredients as the ingredient list does.
    pub text: String,
    /// The ingredients this step uses (`Ingredient.id`), for cook mode.
    pub ingredient_ids: Vec<String>,
    /// A timer cook mode offers for this step, in minutes.
    pub timer_minutes: Option<f64>,
    // ----- ticket #148
    /// The step's picture: the tool or action it names with its ingredients, the Recipe's Dish picture for a
    /// "Serve" step, or `None` when it names neither. Worked out again by the core on each read
    /// (`crate::pictures::step_picture`), like the Recipe's own picture, so Recipes saved before ticket #148 get one
    /// too. Set by the core; not part of what the Agent returns: left out of every derived JSON Schema (the Agent is
    /// shown and validated against them) and added to the screens' contract schema by `crate::schema::contract`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    pub picture: Option<StepPicture>,
    // ----- end ticket #148
}

/// Who wrote a Recipe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Origin {
    /// Written by the person's Agent to fit their Plan.
    Agent { agent: AgentKind },
    /// Read from a recipe video (Video import) by the person's Agent.
    #[serde(rename_all = "camelCase")]
    VideoImport {
        agent: AgentKind,
        source_url: String,
    },
}

/// What the Agent returns when it writes a Recipe (validated against this type's JSON Schema). The core adds
/// `id`, `origin` and `createdAt` to make a [`Recipe`] (and works out its pictures on each read).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecipeDraft {
    /// "Honey Garlic Chicken".
    pub title: String,
    /// a meal-kit service's headline: "with Roasted Broccoli & Jasmine Rice".
    pub subtitle: String,
    pub description: String,
    pub total_minutes: u32,
    pub prep_minutes: u32,
    pub difficulty: Difficulty,
    /// Display tags: "Quick", "Kid Friendly", "Under 650 Calories".
    pub tags: Vec<String>,
    /// The Plan preferences this Recipe fits (Menu filters use them).
    pub preferences: Vec<Preference>,
    /// "chicken", "beef", "salmon", "tofu"... (keeps a Menu's proteins varied).
    pub main_protein: String,
    /// Every major allergen in the Recipe: the union of its ingredients' `contains`, decided by the core
    /// (`crate::allergens`). The Agent sends [] and any list it sends is ignored.
    pub allergens: Vec<Allergen>,
    /// "Large pan", "Baking sheet".
    pub utensils: Vec<String>,
    /// The servings the ingredient amounts are for (usually 2).
    pub base_servings: u8,
    pub ingredients: Vec<Ingredient>,
    /// Per serving. Worked out by the core from the ingredients (`crate::nutrition`), each figure falling back to
    /// the Agent's own where the core's table can't give it ([`Self::nutrition_sources`] says which).
    pub nutrition: Nutrition,
    /// Which `nutrition` figures are HelloFork's and which the Agent's. Set by the core; not part of what the
    /// Agent returns: left out of every JSON Schema (the
    /// Agent is shown and validated against), so `src/contract.ts` is where its shape is written down.
    #[serde(default)]
    #[schemars(skip)]
    pub nutrition_sources: NutritionSources,
    /// The Agent's own per-serving figures, kept the first time the core sees the Recipe so every recompute falls
    /// back to them. Set by the core; not part of what the Agent returns.
    #[serde(default)]
    #[schemars(skip)]
    pub agent_nutrition: Option<Nutrition>,
    /// Ticket #125: the sodium in `nutrition` (HelloFork's) counts `crate::nutrition::SALT_TO_TASTE_TSP` of table
    /// salt per serving for a salt line with no amount ("salt, to taste"). Set by the core; not part of what the
    /// Agent returns, and left out of the JSON when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[schemars(skip)]
    pub salt_assumed: bool,
    pub steps: Vec<Step>,
}

/// A full Recipe in a meal-kit service's shape, US units.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Recipe {
    pub id: RecipeId,
    #[serde(flatten)]
    pub draft: RecipeDraft,
    /// The dish's picture, the same as its Menu card's. Worked out again by the core on each read
    /// (`crate::pictures`), so whatever was stored never counts.
    #[serde(default)]
    pub picture: DishPicture,
    /// Each ingredient's icon by `Ingredient.id`: a name from the bundled icon set, "jar" for an ingredient the
    /// core's table doesn't know. Worked out by the core on each read (`crate::pictures::icon`).
    #[serde(default)]
    pub ingredient_icons: BTreeMap<String, String>,
    /// What to tell the person before they cook it, in whole sentences: what it contains that they avoid, and to check
    /// the label of a gluten-free product when they avoid wheat. Worked out by the core from the Plan on each read
    /// (`crate::recipes::warnings`), so it follows a changed Plan; left out of the JSON when there is nothing to say.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    pub origin: Origin,
    pub created_at: Timestamp,
}

/// A Recipe with its ingredient amounts scaled for `people` (the recipe page's 2/3/4/6 switch, the Box).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ScaledRecipe {
    #[serde(flatten)]
    pub recipe: Recipe,
    pub people: u8,
    /// people / baseServings.
    pub factor: f64,
}
