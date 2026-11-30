//! Plan/Menu service: the Plan, the weeks, each week's Menu and picks, swaps and Past weeks.
//! Owners: ticket #3 (storage, weeks), #8 (Plan picker, Menu writing, swap), #11 (Past weeks, re-add).

use super::Core;
use crate::error::{CoreError, Result};
use crate::types::*;
use crate::weeks;

impl Core {
    /// `menu.getPlan`: The saved Plan, or `None` before the Plan picker.
    pub async fn get_plan(&self) -> Result<Option<Plan>> {
        self.store().await?.plan().await
    }

    /// `menu.savePlan`: Saves the Plan.
    pub async fn save_plan(&self, plan: Plan) -> Result<Plan> {
        self.store().await?.save_plan(&plan).await?;
        Ok(plan)
    }

    /// `menu.listWeeks`: This week and the next two, for the Menu tabs.
    pub async fn list_weeks(&self) -> Result<Vec<WeekSummary>> {
        self.store().await?.list_weeks(weeks::today()).await
    }

    /// `menu.getMenu`: A week's Menu (status `empty` when none was written yet). Poll it while `writing`.
    pub async fn get_menu(&self, week: WeekId) -> Result<Menu> {
        self.store().await?.menu(&week).await
    }

    /// `menu.writeMenu`: Starts the Agent writing the week's cards (about 3x recipes per week), then the full Recipes.
    pub async fn write_menu(&self, _week: WeekId) -> Result<Job> {
        Err(CoreError::not_built_yet("menu.writeMenu"))
    }

    /// `menu.setPicks`: Sets the week's picks (at most the Plan's recipes per week).
    pub async fn set_picks(&self, week: WeekId, picks: Vec<RecipeId>) -> Result<Menu> {
        self.store()
            .await?
            .set_picks(&week, &picks, weeks::today())
            .await
    }

    /// `menu.swapCard`: Starts the Agent writing a replacement for one card.
    pub async fn swap_card(&self, _week: WeekId, _recipe_id: RecipeId) -> Result<Job> {
        Err(CoreError::not_built_yet("menu.swapCard"))
    }

    /// `menu.listPastWeeks`: Earlier weeks with their picks, cooked marks and Order, newest first.
    pub async fn list_past_weeks(&self) -> Result<Vec<PastWeek>> {
        self.store().await?.past_weeks(weeks::today()).await
    }

    /// `menu.addToWeek`: Puts an existing Recipe on a week's Menu (Past weeks re-add) without a new Agent run.
    pub async fn add_to_week(&self, _recipe_id: RecipeId, _week: WeekId) -> Result<Menu> {
        Err(CoreError::not_built_yet("menu.addToWeek"))
    }
}
