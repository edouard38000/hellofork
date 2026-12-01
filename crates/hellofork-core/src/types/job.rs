use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{CartQuestion, RecipeId, Timestamp, WeekId};

/// The long-running work HelloFork does with the Agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    /// Writing a week's Menu cards (then the full Recipes in the background).
    Menu,
    /// Writing one full Recipe.
    Recipe,
    /// Writing a replacement card.
    Swap,
    VideoImport,
    Order,
}

/// Where a job stands. Video import goes queued → downloading → reading → writing → done | no_recipe | failed;
/// Order goes queued → checking_cart → (waiting_for_you) → filling_cart → done | failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Downloading,
    Reading,
    Writing,
    CheckingCart,
    /// Waiting for the person: see `Job.question`, answer with `order.answer`.
    WaitingForYou,
    FillingCart,
    Done,
    /// Video import: the video has no recipe in it (never an invented one).
    NoRecipe,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub done: u32,
    pub total: u32,
}

/// A long-running job. Screens poll `jobs.get` (about once a second) until the status is final
/// (done, no_recipe, failed, cancelled); `menu.getMenu` shows a Menu's cards as they arrive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub kind: JobKind,
    pub status: JobStatus,
    /// Plain words for the progress UI ("Picking the key frames", "Adding 9 of 14 items").
    pub step_label: String,
    pub progress: Option<Progress>,
    pub week: Option<WeekId>,
    /// The Recipe written or imported (recipe, swap, video_import).
    pub recipe_id: Option<RecipeId>,
    /// The OrderResult id (order, when done).
    pub order_id: Option<String>,
    /// The link a Video import started from.
    pub source_url: Option<String>,
    /// Set while `status` is `waiting_for_you`.
    pub question: Option<CartQuestion>,
    /// Why it failed, or why there is no recipe.
    pub error: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
