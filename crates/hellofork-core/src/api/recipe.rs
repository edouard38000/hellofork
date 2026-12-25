//! Recipe service: full Recipes, scaling, cooked marks and cook mode's keep-awake.
//! Owners: ticket #3 (storage), #9 (Recipe writing, scaling, cook mode). The work is in `crate::recipes`.

use super::Core;
use crate::error::{CoreError, ErrorCode, Result};
use crate::recipes;
use crate::types::*;

impl Core {
    /// `recipe.get`: The full Recipe, or `None` while its card's Recipe is still being written. Its `warnings` say
    /// what it contains that the Plan avoids.
    pub async fn get_recipe(&self, id: RecipeId) -> Result<Option<Recipe>> {
        let store = self.store().await?;
        let mut recipe = store.recipe(&id).await?;
        if let (Some(recipe), Some(plan)) = (&mut recipe, store.plan().await?) {
            recipe.warnings = recipes::warnings(&recipe.draft, &plan);
        }
        Ok(recipe)
    }

    /// `recipe.write`: Writes (or rewrites) this card's full Recipe now, ahead of the queue.
    pub async fn write_recipe(&self, id: RecipeId) -> Result<Job> {
        recipes::start(self.store().await?, self.agent_runner(), &id).await
    }

    /// Starts writing every full Recipe a week's Menu is missing, picked cards first, one after another in the
    /// background (the Menu writer starts it after a Menu or swap job; this starts it by hand). Not a contract method.
    pub async fn write_week_recipes(&self, week: WeekId) -> Result<()> {
        let store = self.store().await?.clone();
        let runner = self.agent_runner();
        tokio::spawn(async move {
            let _ = recipes::write_week(&store, &runner, &week).await;
        });
        Ok(())
    }

    /// `recipe.scale`: The Recipe with amounts scaled for `people` (2, 3, 4 or 6), US units, kitchen rounding.
    pub async fn scale_recipe(&self, id: RecipeId, people: u8) -> Result<ScaledRecipe> {
        if !recipes::PEOPLE.contains(&people) {
            return Err(CoreError::new(
                ErrorCode::Invalid,
                "people must be 2, 3, 4 or 6",
            ));
        }
        let recipe = self.get_recipe(id.clone()).await?.ok_or_else(|| {
            CoreError::new(
                ErrorCode::NotFound,
                format!("recipe {id} isn't written yet"),
            )
        })?;
        Ok(recipes::scale_recipe(&recipe, people))
    }

    /// `recipe.markCooked`: Marks a Recipe cooked (or not) in a week; returns its updated card.
    pub async fn mark_cooked(
        &self,
        id: RecipeId,
        week: WeekId,
        cooked: bool,
    ) -> Result<RecipeCard> {
        self.store().await?.set_cooked(&week, &id, cooked).await
    }

    /// `recipe.keepAwake`: Keeps the computer's screen awake while cook mode is open (`keepawake`).
    pub async fn keep_awake(&self, on: bool) -> Result<()> {
        tokio::task::spawn_blocking(move || recipes::awake::set(on))
            .await
            .map_err(|e| CoreError::internal(format!("keep-awake: {e}")))?
    }
}
