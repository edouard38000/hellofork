//! Recipe service: full Recipes, scaling, cooked marks and cook mode's keep-awake.
//! Owners: ticket #3 (storage), #9 (Recipe writing, scaling, cook mode).

use super::Core;
use crate::error::{CoreError, Result};
use crate::types::*;

impl Core {
    /// `recipe.get`: The full Recipe, or `None` while its card's Recipe is still being written.
    pub async fn get_recipe(&self, _id: RecipeId) -> Result<Option<Recipe>> {
        Err(CoreError::not_built_yet("recipe.get"))
    }

    /// `recipe.write`: Writes (or rewrites) this card's full Recipe now, ahead of the queue.
    pub async fn write_recipe(&self, _id: RecipeId) -> Result<Job> {
        Err(CoreError::not_built_yet("recipe.write"))
    }

    /// `recipe.scale`: The Recipe with amounts scaled for `people` (2, 3, 4 or 6), US units, kitchen rounding.
    pub async fn scale_recipe(&self, _id: RecipeId, _people: u8) -> Result<ScaledRecipe> {
        Err(CoreError::not_built_yet("recipe.scale"))
    }

    /// `recipe.markCooked`: Marks a Recipe cooked (or not) in a week; returns its updated card.
    pub async fn mark_cooked(
        &self,
        _id: RecipeId,
        _week: WeekId,
        _cooked: bool,
    ) -> Result<RecipeCard> {
        Err(CoreError::not_built_yet("recipe.markCooked"))
    }

    /// `recipe.keepAwake`: Keeps the computer's screen awake while cook mode is open (`keepawake`).
    pub async fn keep_awake(&self, _on: bool) -> Result<()> {
        Err(CoreError::not_built_yet("recipe.keepAwake"))
    }
}
