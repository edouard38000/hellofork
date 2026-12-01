//! Plan/Menu service: the Plan, the weeks, each week's Menu and picks, swaps and Past weeks.
//! Owners: ticket #3 (storage, weeks), #8 (Plan picker, Menu writing, swap), #11 (Past weeks, re-add).

use super::Core;
use crate::error::{CoreError, ErrorCode, Result};
use crate::menu::MenuWriter;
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

    /// `menu.priceEstimate` (ticket #107): A Plan's typical week as a Price estimate, for the Plan picker: the
    /// demo recipes' typical cost per serving × `people` × `recipes_per_week`. Bundled public prices, no Agent.
    pub async fn price_estimate(
        &self,
        people: u8,
        recipes_per_week: u8,
    ) -> Result<Option<WeekPriceEstimate>> {
        Ok(crate::prices::plan_estimate(people, recipes_per_week))
    }

    /// `menu.getMenu`: A week's Menu (status `empty` when none was written yet). Poll it while `writing`.
    /// A Menu whose writing job died with the last run of the app shows as failed, not writing forever; a failed
    /// Menu carries its reason, and every card its label (`crate::menu::view`).
    pub async fn get_menu(&self, week: WeekId) -> Result<Menu> {
        crate::menu::view(self.store().await?, &week).await
    }

    /// `menu.writeMenu`: Starts the Agent writing the week's cards (about 3x recipes per week), then the full Recipes.
    pub async fn write_menu(&self, week: WeekId) -> Result<Job> {
        self.menu_writer().await?.start_menu(&week).await
    }

    /// `menu.setPicks`: Sets the week's picks (at most the Plan's recipes per week).
    pub async fn set_picks(&self, week: WeekId, picks: Vec<RecipeId>) -> Result<Menu> {
        let store = self.store().await?;
        let menu = store.set_picks(&week, &picks, weeks::today()).await?;
        crate::menu::annotate(store, menu).await
    }

    /// `menu.swapCard`: Starts the Agent writing a replacement for one card.
    pub async fn swap_card(&self, week: WeekId, recipe_id: RecipeId) -> Result<Job> {
        self.menu_writer()
            .await?
            .start_swap(&week, &recipe_id)
            .await
    }

    /// `menu.listPastWeeks`: Earlier weeks with their picks, cooked marks and Order, newest first.
    pub async fn list_past_weeks(&self) -> Result<Vec<PastWeek>> {
        self.store().await?.past_weeks(weeks::today()).await
    }

    /// `menu.addToWeek`: Puts an existing Recipe on a week's Menu (Past weeks re-add) without a new Agent run.
    pub async fn add_to_week(&self, recipe_id: RecipeId, week: WeekId) -> Result<Menu> {
        let store = self.store().await?;
        let menu = crate::past_weeks::add_to_week(store, &recipe_id, &week, weeks::today()).await?;
        crate::menu::annotate(store, menu).await
    }

    /// `menu.markOrdered`: Marks a week Ordered, or takes the mark back (ticket #112). Only the person sets it:
    /// HelloFork can't see Instacart's checkout. An Ordered week shows in Past weeks.
    pub async fn mark_ordered(&self, week: WeekId, ordered: bool) -> Result<WeekSummary> {
        self.store()
            .await?
            .set_ordered(&week, ordered, weeks::today())
            .await
    }

    /// The Menu writer (ticket #8, `crate::menu`): the person's chosen Agent and the store.
    async fn menu_writer(&self) -> Result<MenuWriter> {
        let store = self.store().await?.clone();
        let agent = store.settings().await?.agent.ok_or_else(|| {
            CoreError::new(ErrorCode::Invalid, "Choose your Agent before the Menu.")
        })?;
        Ok(MenuWriter {
            store,
            runner: self.agent_runner(),
            agent,
        })
    }
}
