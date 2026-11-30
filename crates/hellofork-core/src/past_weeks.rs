//! Past weeks (ticket #11): bring a Recipe the person already has back onto a coming week's Menu.
//!
//! Listing Past weeks is storage (`Store::past_weeks`); this module holds the re-add, which copies the
//! existing Recipe's card onto the week's Menu. No Agent runs: the full Recipe is already stored under the
//! same id, so the copied card is `ready` and opens through the usual recipe route.

use chrono::NaiveDate;

use crate::error::{CoreError, ErrorCode, Result};
use crate::store::Store;
use crate::types::*;
use crate::video::card_for;
use crate::weeks;

/// Puts the Recipe `recipe_id` on `week`'s Menu and returns that Menu. The week must be this week or a
/// coming one. The card is the newest one stored for that Recipe, with its cooked mark cleared; a Recipe
/// with no card anywhere gets one built from the Recipe itself. Re-adding a Recipe already on that Menu
/// changes nothing. A Menu with no cards (empty, or failed before any) becomes `ready` with this one
/// card; a Menu the Agent is still writing keeps writing, with this card at the end.
pub async fn add_to_week(
    store: &Store,
    recipe_id: &str,
    week: &str,
    today: NaiveDate,
) -> Result<Menu> {
    let week = weeks::parse(week)?;
    if weeks::kind(&week, today)? == WeekKind::Past {
        return Err(CoreError::new(
            ErrorCode::Invalid,
            "a past week's Menu can't change: pick this week or a coming one",
        ));
    }
    let recipe = store.recipe(recipe_id).await?.ok_or_else(|| {
        CoreError::new(ErrorCode::NotFound, format!("recipe {recipe_id} not found"))
    })?;
    if store.card(&week, recipe_id).await?.is_some() {
        return store.menu(&week).await;
    }
    let card = match store.find_card(recipe_id).await? {
        Some((_, card)) => RecipeCard {
            cooked: false,
            // The full Recipe is stored, whatever the old card last said.
            recipe_status: RecipeStatus::Ready,
            ..card
        },
        None => RecipeCard {
            label: None,
            ..card_for(
                &recipe.id,
                &recipe.draft,
                recipe.photo.clone(),
                recipe.origin.clone(),
            )
        },
    };
    let before = store.menu(&week).await?;
    // No cards yet (never written, or a write that failed before any card): a re-added card alone is a
    // finished Menu. Set before `add_card`, which would otherwise open the Menu as `writing`.
    let was_empty =
        before.cards.is_empty() && matches!(before.status, MenuStatus::Empty | MenuStatus::Failed);
    if was_empty {
        store
            .set_menu_status(&week, MenuStatus::Ready, None)
            .await?;
    }
    if let Err(e) = store.add_card(&week, &card).await {
        if was_empty {
            let _ = store
                .set_menu_status(&week, before.status, before.job_id.as_deref())
                .await;
        }
        return Err(e);
    }
    store.menu(&week).await
}
