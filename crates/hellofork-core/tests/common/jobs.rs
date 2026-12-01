//! Waiting on a Job's end, as the screens do (tickets #127 and #130). The tests in `tests/it/` share one copy.

use std::time::{Duration, Instant};

use hellofork_core::Store;
use hellofork_core::types::*;

/// A Job that never ends, not a slow one.
pub const HANG: Duration = Duration::from_secs(300);

/// Waits for the Job's end, however long a loaded runner takes (ticket #127: a 10 s budget ran out on CI). The
/// limit only catches a Job that never ends, so a hang fails here instead of at the suite's own timeout.
pub async fn finish(store: &Store, id: &str) -> Job {
    let start = Instant::now();
    loop {
        let job = store.job(id).await.unwrap().unwrap();
        if matches!(job.status, JobStatus::Done | JobStatus::Failed) {
            return job;
        }
        assert!(start.elapsed() < HANG, "job {id} never finished: {job:?}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// [`finish`], then waits for the full Recipes the Job set writing in the background (`MenuWriter::write_recipes`)
/// to be written, so the test's next write doesn't race them (ticket #127: "database is locked" on a loaded runner).
/// Only each Recipe Job's own last save may still follow; the store's busy timeout covers that one.
/// Only for a store whose Settings name an Agent: without one nothing writes the Recipes and the cards stay cards.
pub async fn finish_and_settle(store: &Store, id: &str) -> Job {
    let job = finish(store, id).await;
    let week = job.week.clone().unwrap();
    let start = Instant::now();
    loop {
        let menu = store.menu(&week).await.unwrap();
        let busy: Vec<&str> = menu
            .cards
            .iter()
            .filter(|c| matches!(c.recipe_status, RecipeStatus::Card | RecipeStatus::Writing))
            .map(|c| c.id.as_str())
            .collect();
        if busy.is_empty() {
            return job;
        }
        assert!(
            start.elapsed() < HANG,
            "{week}'s Recipes never settled: {busy:?}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}
