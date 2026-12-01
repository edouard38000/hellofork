//! Past weeks (ticket #11): bring a Recipe the person already has back onto a coming week's Menu.
//! "Add to my Box" (ticket #111) does the same and also picks it, within the Plan's recipes per week.
//!
//! Listing Past weeks is storage (`Store::past_weeks`); this module holds the re-add, which copies the
//! existing Recipe's card onto the week's Menu. No Agent runs: the full Recipe is already stored under the
//! same id, so the copied card is `ready` and opens through the usual recipe route.

use chrono::NaiveDate;

use crate::error::{CoreError, ErrorCode, Result};
use crate::menu::{add_card_locked, start_lock};
use crate::store::{CardSource, Store};
use crate::types::*;
use crate::video::card_for;
use crate::weeks;

/// Puts the Recipe `recipe_id` on `week`'s Menu and returns that Menu. The week must be this week or a
/// coming one. The card is the newest one stored for that Recipe, with its cooked mark cleared; a Recipe
/// with no card anywhere gets one built from the Recipe itself. Re-adding a Recipe already on that Menu
/// changes nothing. A Menu with no cards (empty, or failed before any) becomes `ready` with this one
/// card; a Menu the Agent is still writing keeps writing, with this card at the end. The card is the
/// person's ([`CardSource::Person`]): writing a new Menu for that week keeps it, and its pick.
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
    // The Menu writer's lock: "Write my Menu" can't start between the reads below and the card landing.
    let _lock = start_lock().lock().await;
    add_to_week_locked(store, recipe_id, &week).await
}

/// [`add_to_week`] for a caller that already checked the week and holds [`start_lock`].
async fn add_to_week_locked(store: &Store, recipe_id: &str, week: &str) -> Result<Menu> {
    let recipe = store.recipe(recipe_id).await?.ok_or_else(|| {
        CoreError::new(ErrorCode::NotFound, format!("recipe {recipe_id} not found"))
    })?;
    if store.card(week, recipe_id).await?.is_some() {
        return store.menu(week).await;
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
    add_card_locked(store, week, &card, CardSource::Person).await?;
    store.menu(week).await
}

/// "Add to my Box": puts the Recipe `recipe_id` on `week`'s Menu ([`add_to_week`]) and picks it, within the
/// Plan's recipes per week like the Menu ([`Store::set_picks`]). A Recipe already picked there changes nothing.
/// When the week's picks are already full, it answers [`AddToBoxOutcome::Full`] and changes nothing, unless
/// `swap_out` names one of those picks: that pick then gives its place to this Recipe (its card stays on the
/// Menu). No Agent runs.
pub async fn add_to_box(
    store: &Store,
    recipe_id: &str,
    week: &str,
    swap_out: Option<&str>,
    today: NaiveDate,
) -> Result<AddToBox> {
    let week = weeks::parse(week)?;
    if weeks::kind(&week, today)? == WeekKind::Past {
        return Err(CoreError::new(
            ErrorCode::Invalid,
            "a past week's Box can't change: pick this week or a coming one",
        ));
    }
    // Held to the end: "Write my Menu" and a swap's start can't land between the reads and the picks.
    let _lock = start_lock().lock().await;
    let mut picks = store.picks(&week).await?;
    if picks.iter().any(|p| p == recipe_id) {
        let menu = store.menu(&week).await?;
        return Ok(AddToBox {
            outcome: AddToBoxOutcome::Picked,
            menu,
        });
    }
    if let Some(out) = swap_out {
        let at = picks.iter().position(|p| p == out).ok_or_else(|| {
            CoreError::new(ErrorCode::Invalid, format!("{out} isn't picked in {week}"))
        })?;
        picks.remove(at);
    }
    if picks.len() >= store.pick_limit().await? as usize {
        let menu = store.menu(&week).await?;
        return Ok(AddToBox {
            outcome: AddToBoxOutcome::Full,
            menu,
        });
    }
    store.recipe(recipe_id).await?.ok_or_else(|| {
        CoreError::new(ErrorCode::NotFound, format!("recipe {recipe_id} not found"))
    })?;
    add_to_week_locked(store, recipe_id, &week).await?;
    picks.push(recipe_id.to_string());
    let menu = store.set_picks(&week, &picks, today).await?;
    Ok(AddToBox {
        outcome: AddToBoxOutcome::Picked,
        menu,
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// The re-add waits for the Menu writer's start lock, so it can't land between a rewrite's checks and its
    /// start (which clears the Agent's cards).
    #[tokio::test]
    async fn re_add_waits_for_the_menu_writers_start_lock() {
        let store = Store::in_memory().await.unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../src/data/fixtures/recipes.json");
        let recipes: Vec<Recipe> =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        store.save_recipe(&recipes[0]).await.unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();

        let held = start_lock().lock().await;
        let task = {
            let store = store.clone();
            let id = recipes[0].id.clone();
            tokio::spawn(async move { add_to_week(&store, &id, "2026-W50", today).await })
        };
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(
            !task.is_finished(),
            "the re-add ran while the lock was held"
        );
        assert!(store.cards("2026-W50").await.unwrap().is_empty());
        // What "Write my Menu" does under the lock. A re-add that had read the Menu before the lock would
        // still think it empty and mark it `ready` with no job.
        store.start_menu("2026-W50", Some("j_w")).await.unwrap();

        drop(held);
        let menu = tokio::time::timeout(Duration::from_secs(5), task)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(menu.cards.len(), 1);
        assert_eq!(menu.status, MenuStatus::Writing);
        assert_eq!(menu.job_id.as_deref(), Some("j_w"));
    }
}
