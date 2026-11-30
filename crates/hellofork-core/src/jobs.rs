//! Jobs cut off by a restart (ticket #25). Every job runs inside the app's process, so when Core opens its store
//! nothing can still be running: a job saved in a non-final status was stopped when HelloFork closed, and its
//! screen would poll it forever. [`fail_unfinished`] ends each one as `failed`, whatever its kind, and puts back
//! the rows they had marked `writing` so the screens offer to try again.
//!
//! That holds for one process per data folder (the app); a second process opening the same folder, such as
//! `hellofork-dev call --data-dir <the app's folder>` while the app runs, would fail the app's live jobs.
//!
//! An Order waiting for the person (`waiting_for_you`) hasn't touched the cart yet, so failing it is safe; one
//! cut off while filling the cart says to try again, and the cart shows what got in.

use crate::error::Result;
use crate::store::{Store, now};
use crate::types::*;

/// The reason every job cut off by a restart ends with.
pub const CLOSED_WHILE_RUNNING: &str = "HelloFork was closed while this ran; try again";

/// Ends every unfinished job as failed, a Menu left `writing` as `failed` and a card whose full Recipe was left
/// `writing` as `ready` (an earlier Recipe is still saved) or `failed` (queued again). Core runs it once, when it opens its store, before any job can
/// start.
pub async fn fail_unfinished(store: &Store) -> Result<()> {
    for job in store.unfinished_jobs().await? {
        let job = Job {
            status: JobStatus::Failed,
            step_label: "Stopped".into(),
            question: None,
            error: Some(CLOSED_WHILE_RUNNING.into()),
            updated_at: now(),
            ..job
        };
        store.save_job(&job).await?;
    }
    // Swept by status, not by job: a Menu or card can be left `writing` by a job already saved as final.
    for week in store.writing_menu_weeks().await? {
        store
            .set_menu_status(&week, MenuStatus::Failed, None)
            .await?;
    }
    for id in store.writing_recipe_ids().await? {
        let status = if store.recipe(&id).await?.is_some() {
            RecipeStatus::Ready
        } else {
            RecipeStatus::Failed
        };
        store.set_recipe_status(&id, status).await?;
    }
    Ok(())
}
