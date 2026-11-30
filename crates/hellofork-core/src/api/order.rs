//! Box/Order service: the week's Box (merged, scaled, Pantry split), the Order run with Cart Fill rules,
//! and the Store list. Owners: ticket #7 (Box), #10 (Order, Store list).

use super::Core;
use crate::error::{CoreError, Result};
use crate::types::*;

impl Core {
    /// `order.getBox`: The week's Box: picked Recipes scaled to the Plan's people, merged, Pantry items flagged.
    pub async fn get_box(&self, _week: WeekId) -> Result<WeekBox> {
        Err(CoreError::not_built_yet("order.getBox"))
    }

    /// `order.setPantry`: Moves a line between Pantry and the Order.
    pub async fn set_pantry(
        &self,
        _week: WeekId,
        _line_id: String,
        _pantry: bool,
    ) -> Result<WeekBox> {
        Err(CoreError::not_built_yet("order.setPantry"))
    }

    /// `order.setChecked`: Ticks a line on the Box checklist.
    pub async fn set_checked(
        &self,
        _week: WeekId,
        _line_id: String,
        _checked: bool,
    ) -> Result<WeekBox> {
        Err(CoreError::not_built_yet("order.setChecked"))
    }

    /// `order.start`: The Order press: starts the Agent's Order run (the only cart write). Full-cart-fill Agents only.
    pub async fn start_order(&self, _week: WeekId) -> Result<Job> {
        Err(CoreError::not_built_yet("order.start"))
    }

    /// `order.answer`: Answers the Order job's question about a non-empty cart.
    pub async fn answer_order(&self, _job_id: String, _answer: CartAnswer) -> Result<Job> {
        Err(CoreError::not_built_yet("order.answer"))
    }

    /// `order.getResult`: The week's last Order result, or `None`.
    pub async fn get_order_result(&self, _week: WeekId) -> Result<Option<OrderResult>> {
        Err(CoreError::not_built_yet("order.getResult"))
    }

    /// `order.storeList`: The Store list: one Instacart search link per Order line (no Agent run).
    pub async fn store_list(&self, _week: WeekId) -> Result<StoreList> {
        Err(CoreError::not_built_yet("order.storeList"))
    }
}
