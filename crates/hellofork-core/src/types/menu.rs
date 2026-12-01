use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    Difficulty, DishPicture, NutritionGoal, OrderResult, Origin, Preference, PriceEstimate,
    RecipeId, Timestamp, WeekId,
};

/// Where a week sits: before this week, this week, or one of the next two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WeekKind {
    Past,
    Current,
    Upcoming,
}

/// Where a week's Menu stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MenuStatus {
    /// No Menu yet: `menu.writeMenu` starts one.
    Empty,
    /// The Agent is writing cards; `cards` fills as they arrive.
    Writing,
    /// Every card is in (full Recipes may still be writing: see `RecipeCard.recipeStatus`).
    Ready,
    Failed,
}

/// Where a card's full Recipe stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RecipeStatus {
    /// Only the card exists; the full Recipe is queued.
    Card,
    Writing,
    Ready,
    Failed,
}

/// A card's label: HelloFork's own small set, derived by the core from the card's data each time a Menu is read
/// (see `hellofork_core::menu::card_label`), at most one per card. The screens hold the words and the one-line
/// explanation for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CardLabel {
    /// Marked as cooked in an earlier week (a Past weeks re-add).
    CookedBefore,
    /// Written from a recipe video (Video import).
    FromVideo,
    /// 25 minutes or less from start to plate.
    Quick,
    /// Fits the High Protein preference.
    HighProtein,
    /// 650 calories or less per serving.
    Light,
}

/// Reads a stored card's label, dropping one this version doesn't know (older cards stored free text such as
/// "From a video"); the Menu service derives the label again when it reads the Menu.
fn known_label<'de, D>(d: D) -> std::result::Result<Option<CardLabel>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Option::<serde_json::Value>::deserialize(d)?;
    Ok(raw.and_then(|v| serde_json::from_value(v).ok()))
}

/// A badge on a Menu card: one nutrition goal its Recipe meets, with the figure that meets it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GoalBadge {
    pub goal: NutritionGoal,
    /// The badge's words with the per-serving figure: "High protein · 38 g".
    pub text: String,
}

/// One week in the tabs (this week and the next two) or in Past weeks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WeekSummary {
    pub id: WeekId,
    /// Monday, "2026-11-30".
    pub start_date: String,
    /// Sunday, "2026-12-06".
    pub end_date: String,
    /// "Nov 30 – Dec 6".
    pub label: String,
    pub kind: WeekKind,
    pub menu_status: MenuStatus,
    pub picks: u32,
    pub cooked: u32,
    /// Ordered: the person said they placed this week's Order on Instacart (`menu.markOrdered`). Never inferred
    /// from an Order run: HelloFork can't see Instacart's checkout. Same as `ordered_at` being set.
    pub ordered: bool,
    /// When the person marked the week Ordered; `null` while it isn't.
    pub ordered_at: Option<Timestamp>,
}

/// A recipe card in the Menu grid. Its full Recipe (same id) comes from `recipe.get` once written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecipeCard {
    pub id: RecipeId,
    pub title: String,
    pub subtitle: String,
    pub total_minutes: u32,
    /// Per serving.
    pub calories: u32,
    pub difficulty: Difficulty,
    pub tags: Vec<String>,
    pub preferences: Vec<Preference>,
    pub main_protein: String,
    /// The card's label, or none. Derived by the core when the Menu is read.
    #[serde(default, deserialize_with = "known_label")]
    pub label: Option<CardLabel>,
    /// The card's picture: its written Recipe's (`crate::pictures::recipe_picture`), else drawn from its title,
    /// subtitle and main protein (`crate::pictures::dish`). Worked out by the core whenever a card is made or read.
    #[serde(default)]
    pub picture: DishPicture,
    /// The nutrition goals this card's written Recipe meets, from the core's own per-serving nutrition
    /// (`crate::goals`). Empty until the Recipe is written. Derived by the core whenever a card is read, with
    /// every goal met; a Menu keeps only the Plan's nutrition goals, in the Plan's order
    /// ([`crate::menu::annotate`]), so another screen that shows them must filter them the same way.
    #[serde(default)]
    pub badges: Vec<GoalBadge>,
    /// Ticket #107: its written Recipe's Price estimate per serving (`crate::prices::recipe_estimate`), worked
    /// out by the core whenever a card is read; `null` until the Recipe is written or when none of its
    /// ingredients can be priced.
    #[serde(default)]
    pub price_estimate: Option<PriceEstimate>,
    pub recipe_status: RecipeStatus,
    pub origin: Origin,
    /// Marked as cooked in this card's week.
    pub cooked: bool,
}

/// What the Agent returns for one card when it writes a Menu (the core adds the rest of [`RecipeCard`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecipeCardDraft {
    pub title: String,
    pub subtitle: String,
    pub total_minutes: u32,
    pub calories: u32,
    pub difficulty: Difficulty,
    pub tags: Vec<String>,
    pub preferences: Vec<Preference>,
    pub main_protein: String,
}

/// What the Agent returns when it writes a Menu's cards (or one card, for a swap).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MenuDraft {
    pub cards: Vec<RecipeCardDraft>,
}

/// One week's Menu: the cards on offer and the person's picks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Menu {
    pub week: WeekId,
    pub status: MenuStatus,
    /// In display order; grows while `status` is `writing`.
    pub cards: Vec<RecipeCard>,
    /// Picked card ids, at most `pickLimit`.
    pub picks: Vec<RecipeId>,
    /// The Plan's recipes per week.
    pub pick_limit: u8,
    /// The job writing this Menu, while it runs.
    pub job_id: Option<String>,
    /// Why the Menu failed, in words for the person (status `failed` only): the failed Menu job's reason, kept
    /// across reloads and set even when the job failed before the screen first asked (Agent not installed).
    pub error: Option<String>,
    /// Every card id in the order "Pick for me" takes them: cards fitting the Plan's first preference, then its
    /// next, then any card, each group in display order.
    pub suggested_picks: Vec<RecipeId>,
    /// A word about the Menu for the person, shown above the cards, or null: in Demo mode, when fewer demo recipes
    /// fit the Plan than a Menu offers, how many did and what to do about it. Derived by the core on each read.
    pub note: Option<String>,
}

/// What "Add to my Box" did (`videoImport.addToBox`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AddToBoxOutcome {
    /// The recipe is on the week's Menu and picked into its Box (also when it already was).
    Picked,
    /// The week's Box already holds the Plan's recipes per week: nothing changed. Ask again with one pick to swap out.
    Full,
}

/// The answer to "Add to my Box": what happened and the week's Menu after it (unchanged when `full`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AddToBox {
    pub outcome: AddToBoxOutcome,
    pub menu: Menu,
}

/// One earlier week in Past weeks: what was picked, what was cooked (`RecipeCard.cooked`) and the Order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PastWeek {
    pub week: WeekSummary,
    /// The picked cards only.
    pub picks: Vec<RecipeCard>,
    pub order: Option<OrderResult>,
}
