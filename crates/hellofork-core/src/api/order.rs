//! Box/Order service: the week's Box (merged, scaled, Pantry split), the Order run with Cart Fill rules,
//! and the Store list. Owners: ticket #7 (Box), #10 (Order, Store list: the work is in `crate::order`).

use super::Core;
use crate::error::{CoreError, ErrorCode, Result};
use crate::order;
use crate::shopping::{BoxMarks, build_box};
use crate::types::*;

impl Core {
    /// `order.getBox`: The week's Box: picked Recipes scaled to the Plan's people, merged, Pantry items flagged.
    pub async fn get_box(&self, week: WeekId) -> Result<WeekBox> {
        check_week(&week)?;
        // Same lock as the marks: a refresh must not save over a tick made while it computed.
        let _guard = MARKS.lock().await;
        let marks = self.box_marks(&week).await?;
        let week_box = self.compute_box(week, &marks).await?;
        // Kept current in storage, so the Order (ticket #10) and Past weeks read what the person saw.
        self.store().await?.save_box(&week_box).await?;
        Ok(week_box)
    }

    /// `order.setPantry`: Moves a line between Pantry and the Order.
    pub async fn set_pantry(&self, week: WeekId, line_id: String, pantry: bool) -> Result<WeekBox> {
        self.mark_line(week, line_id, |marks, id| {
            marks.pantry.insert(id.to_string(), pantry);
        })
        .await
    }

    /// `order.setChecked`: Ticks a line on the Box checklist.
    pub async fn set_checked(
        &self,
        week: WeekId,
        line_id: String,
        checked: bool,
    ) -> Result<WeekBox> {
        self.mark_line(week, line_id, |marks, id| {
            if checked {
                marks.checked.insert(id.to_string());
            } else {
                marks.checked.remove(id);
            }
        })
        .await
    }

    /// `order.start`: The Order press: starts the Agent's Order run (the only cart write). Full-cart-fill Agents only.
    pub async fn start_order(&self, week: WeekId) -> Result<Job> {
        check_week(&week)?;
        let settings = self.get_settings().await?;
        // Demo mode never touches Instacart: its Order is the Store list (ticket #94).
        if settings.agent == Some(AgentKind::Demo) {
            return Err(CoreError::new(
                ErrorCode::Invalid,
                "Demo mode doesn't fill an Instacart cart: use the Store list instead.",
            ));
        }
        let menu = self.get_menu(week.clone()).await?;
        let week_box = self.get_box(week).await?;
        // A pick with no Recipe yet isn't in the Box: ordering now would leave its ingredients out.
        let missing: Vec<_> = menu
            .picks
            .iter()
            .filter(|id| !week_box.recipe_ids.contains(id))
            .collect();
        let failed = missing
            .iter()
            .filter(|id| {
                menu.cards
                    .iter()
                    .any(|c| &&c.id == *id && c.recipe_status == RecipeStatus::Failed)
            })
            .count();
        let writing = missing.len() - failed;
        let n = |k: usize| {
            if k == 1 {
                "1 picked recipe".to_string()
            } else {
                format!("{k} picked recipes")
            }
        };
        if failed > 0 {
            return Err(CoreError::new(
                ErrorCode::Invalid,
                format!(
                    "{} couldn't be written. Swap {} or write {} again on the Menu, then order.",
                    n(failed),
                    if failed == 1 { "it" } else { "them" },
                    if failed == 1 { "it" } else { "them" }
                ),
            ));
        }
        if writing > 0 {
            return Err(CoreError::new(
                ErrorCode::Invalid,
                format!(
                    "{} {} still being written. Order once your Box has all of them.",
                    n(writing),
                    if writing == 1 { "is" } else { "are" }
                ),
            ));
        }
        let db = self.store().await?.clone();
        order::run::start(db, self.agent_runner(), &week_box, &settings).await
    }

    /// `order.answer`: Answers the Order job's question about a non-empty cart.
    pub async fn answer_order(&self, job_id: String, answer: CartAnswer) -> Result<Job> {
        let db = self.store().await?.clone();
        order::run::answer(db, self.agent_runner(), &job_id, answer).await
    }

    /// `order.getResult`: The week's last Order result, or `None`.
    pub async fn get_order_result(&self, week: WeekId) -> Result<Option<OrderResult>> {
        check_week(&week)?;
        let mut result = self.store().await?.latest_order(&week).await?;
        // A result saved before #101 may have no link: give it the Store's Instacart page, like a new one.
        if let Some(r) = result.as_mut() {
            let url = order::checkout_or_store(r.checkout_url.as_deref(), &r.store);
            r.checkout_url = Some(url);
        }
        Ok(result)
    }

    /// `order.storeList`: The Store list: one Instacart search link per Order line (no Agent run).
    pub async fn store_list(&self, week: WeekId) -> Result<StoreList> {
        check_week(&week)?;
        let week_box = self.get_box(week).await?;
        let settings = self.get_settings().await?;
        Ok(order::store_list(&week_box, settings.store.as_ref()))
    }
}

// ----- The Box (ticket #7) --------------------------------------------------------------------------------------

/// The Box is computed from the Plan's people, the week's picked Recipes and the person's Pantry staples (ticket
/// #3's storage, through the Plan/Menu, Recipe and Settings services), and saved after each computation. The
/// person's marks (Pantry moves, ticks) are read back from the saved Box. Tests give fixtures to [`build_box`].
impl Core {
    async fn compute_box(&self, week: WeekId, marks: &BoxMarks) -> Result<WeekBox> {
        let plan = self
            .get_plan()
            .await?
            .ok_or_else(|| CoreError::new(ErrorCode::Invalid, "Pick a Plan before the Box."))?;
        let menu = self.get_menu(week.clone()).await?;
        let mut recipes = Vec::with_capacity(menu.picks.len());
        for id in &menu.picks {
            // A pick whose full Recipe is still being written joins the Box once it is.
            if let Some(recipe) = self.get_recipe(id.clone()).await? {
                recipes.push(recipe);
            }
        }
        let staples = self.get_settings().await?.staples;
        Ok(build_box(week, plan.people, &recipes, &staples, marks))
    }

    /// The person's marks on the saved Box: the lines they moved, the lines they ticked.
    async fn box_marks(&self, week: &str) -> Result<BoxMarks> {
        let mut marks = BoxMarks::default();
        if let Some(saved) = self.store().await?.week_box(week).await? {
            for line in saved.lines {
                if line.pantry_set_by_you {
                    marks.pantry.insert(line.id.clone(), line.pantry);
                }
                if line.checked {
                    marks.checked.insert(line.id);
                }
            }
        }
        Ok(marks)
    }

    async fn mark_line(
        &self,
        week: WeekId,
        line_id: String,
        mark: impl FnOnce(&mut BoxMarks, &str),
    ) -> Result<WeekBox> {
        check_week(&week)?;
        // One mark at a time, so two quick ticks from the phone and the desktop don't lose one.
        let _guard = MARKS.lock().await;
        let mut marks = self.box_marks(&week).await?;
        let current = self.compute_box(week.clone(), &marks).await?;
        if !current.lines.iter().any(|l| l.id == line_id) {
            return Err(CoreError::new(
                ErrorCode::NotFound,
                format!("No line {line_id} in the {week} Box."),
            ));
        }
        mark(&mut marks, &line_id);
        let week_box = self.compute_box(week, &marks).await?;
        self.store().await?.save_box(&week_box).await?;
        Ok(week_box)
    }
}

static MARKS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// A week id is "2026-W49": anything else is refused with a clear message.
fn check_week(week: &str) -> Result<()> {
    let ok = week.len() == 8
        && week.as_bytes()[4..6] == *b"-W"
        && week[..4].bytes().all(|b| b.is_ascii_digit())
        && week[6..].bytes().all(|b| b.is_ascii_digit());
    if ok {
        Ok(())
    } else {
        Err(CoreError::new(
            ErrorCode::InvalidArgs,
            format!("{week:?} is not an ISO week like 2026-W49"),
        ))
    }
}
