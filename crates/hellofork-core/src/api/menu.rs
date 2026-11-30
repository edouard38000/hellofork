//! Plan/Menu service: the Plan, the weeks, each week's Menu and picks, swaps and Past weeks.
//! Owners: ticket #3 (storage, weeks), #8 (Plan picker, Menu writing, swap), #11 (Past weeks, re-add).

use super::Core;
use crate::error::{CoreError, Result};
use crate::types::*;

impl Core {
    /// `menu.getPlan`: The saved Plan, or `None` before the Plan picker.
    pub async fn get_plan(&self) -> Result<Option<Plan>> {
        Err(CoreError::not_built_yet("menu.getPlan"))
    }

    /// `menu.savePlan`: Saves the Plan.
    pub async fn save_plan(&self, _plan: Plan) -> Result<Plan> {
        Err(CoreError::not_built_yet("menu.savePlan"))
    }

    /// `menu.listWeeks`: This week and the next two, for the Menu tabs.
    pub async fn list_weeks(&self) -> Result<Vec<WeekSummary>> {
        Err(CoreError::not_built_yet("menu.listWeeks"))
    }

    /// `menu.getMenu`: A week's Menu (status `empty` when none was written yet). Poll it while `writing`.
    pub async fn get_menu(&self, _week: WeekId) -> Result<Menu> {
        Err(CoreError::not_built_yet("menu.getMenu"))
    }

    /// `menu.writeMenu`: Starts the Agent writing the week's cards (about 3x recipes per week), then the full Recipes.
    pub async fn write_menu(&self, _week: WeekId) -> Result<Job> {
        Err(CoreError::not_built_yet("menu.writeMenu"))
    }

    /// `menu.setPicks`: Sets the week's picks (at most the Plan's recipes per week).
    pub async fn set_picks(&self, _week: WeekId, _picks: Vec<RecipeId>) -> Result<Menu> {
        Err(CoreError::not_built_yet("menu.setPicks"))
    }

    /// `menu.swapCard`: Starts the Agent writing a replacement for one card.
    pub async fn swap_card(&self, _week: WeekId, _recipe_id: RecipeId) -> Result<Job> {
        Err(CoreError::not_built_yet("menu.swapCard"))
    }

    /// `menu.listPastWeeks`: Earlier weeks with their picks, cooked marks and Order, newest first.
    pub async fn list_past_weeks(&self) -> Result<Vec<PastWeek>> {
        Err(CoreError::not_built_yet("menu.listPastWeeks"))
    }

    /// `menu.addToWeek`: Puts an existing Recipe on a week's Menu (Past weeks re-add) without a new Agent run.
    pub async fn add_to_week(&self, _recipe_id: RecipeId, _week: WeekId) -> Result<Menu> {
        Err(CoreError::not_built_yet("menu.addToWeek"))
    }
}
