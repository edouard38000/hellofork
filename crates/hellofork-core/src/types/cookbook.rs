//! The Cookbook and Ratings (ticket #108).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{RecipeCard, RecipeId, Timestamp};

/// How a Recipe got into the Cookbook.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CookbookSource {
    /// The person pressed Save (Menu quick view, Recipe page).
    Saved,
    /// It came from a Video import: every import lands in the Cookbook.
    Imported,
}

/// One Recipe's place in the Cookbook and its Rating (`cookbook.get`, and the answer to save, unsave and rate).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CookbookStatus {
    pub recipe_id: RecipeId,
    /// How it got into the Cookbook; `null` while it isn't in it.
    pub source: Option<CookbookSource>,
    /// When it got into the Cookbook; `null` while it isn't in it.
    pub saved_at: Option<Timestamp>,
    /// The person's Rating, 1 to 5 stars; `null` before they rate it.
    pub rating: Option<u8>,
}

/// One Recipe in the Cookbook screen (`cookbook.list`): its card (picture, title, time, calories), how it got there
/// and its Rating.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CookbookEntry {
    /// The newest card stored for the Recipe (its cooked mark cleared), or one built from the Recipe itself.
    /// `recipeStatus` says whether the full Recipe is written yet.
    pub card: RecipeCard,
    pub source: CookbookSource,
    pub saved_at: Timestamp,
    /// 1 to 5 stars, or `null`.
    pub rating: Option<u8>,
}
