//! Similar recipes (ticket #110). The work is in `crate::similar`.

use super::Core;
use crate::error::Result;
use crate::types::*;

impl Core {
    /// `recipe.similar`: The Recipe page's "Similar recipes" row: up to 8 written Recipes the person already has
    /// (past Menus, the Cookbook, this week), most similar first, never itself nor a dish rated 1-2; empty when
    /// nothing is similar. No Agent runs and nothing is written.
    pub async fn similar_recipes(&self, id: RecipeId) -> Result<Vec<RecipeCard>> {
        crate::similar::similar(self.store().await?, &id).await
    }
}
