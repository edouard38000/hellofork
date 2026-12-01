//! Cookbook service and Ratings (ticket #108): the Recipes the person keeps, on this computer only, and their 1-5
//! stars. The work is in `crate::cookbook`; putting a Recipe on a week is "Add to my Box" (`crate::past_weeks`).

use super::Core;
use crate::error::Result;
use crate::types::*;

impl Core {
    /// `cookbook.list`: The Cookbook, newest first: every saved and imported Recipe with its card and Rating.
    pub async fn list_cookbook(&self) -> Result<Vec<CookbookEntry>> {
        crate::cookbook::list(self.store().await?).await
    }

    /// `cookbook.get`: One Recipe's place in the Cookbook and its Rating.
    pub async fn cookbook_status(&self, recipe_id: RecipeId) -> Result<CookbookStatus> {
        self.store().await?.cookbook_status(&recipe_id).await
    }

    /// `cookbook.save`: Saves a Recipe (or a Menu card whose Recipe is still being written) to the Cookbook.
    pub async fn save_to_cookbook(&self, recipe_id: RecipeId) -> Result<CookbookStatus> {
        crate::cookbook::save(self.store().await?, &recipe_id).await
    }

    /// `cookbook.unsave`: Takes a Recipe out of the Cookbook, saved or imported. Its Rating stays.
    pub async fn unsave_from_cookbook(&self, recipe_id: RecipeId) -> Result<CookbookStatus> {
        let store = self.store().await?;
        store.unsave_from_cookbook(&recipe_id).await?;
        store.cookbook_status(&recipe_id).await
    }

    /// `cookbook.putOnWeek`: Puts a Cookbook Recipe on `week`'s Menu and picks it, within the Plan's recipes per
    /// week, exactly as Video import's "Add to my Box": a full week answers `full` and changes nothing; `swap_out`
    /// (one of the week's picks) makes room. No Agent runs.
    pub async fn put_on_week(
        &self,
        recipe_id: RecipeId,
        week: WeekId,
        swap_out: Option<RecipeId>,
    ) -> Result<AddToBox> {
        self.add_imported_to_box(recipe_id, week, swap_out).await
    }

    /// `recipe.rate`: Rates a Recipe 1 to 5 stars (Cook mode's end screen, the Recipe page, Past weeks). The
    /// Menu writer tells the Agent what was rated high and low, and never puts a dish rated 1-2 on a new Menu.
    pub async fn rate_recipe(&self, id: RecipeId, stars: u8) -> Result<CookbookStatus> {
        crate::cookbook::rate(self.store().await?, &id, stars).await
    }
}
