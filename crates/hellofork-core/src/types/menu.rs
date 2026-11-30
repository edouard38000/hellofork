use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Difficulty, OrderResult, Origin, Photo, Preference, RecipeId, WeekId};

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
    pub ordered: bool,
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
    /// A pill on the card ("New", "Quick"), or none.
    pub label: Option<String>,
    /// `null` until the Photos service resolved `photoQuery`.
    pub photo: Option<Photo>,
    pub photo_query: String,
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
    pub photo_query: String,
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
