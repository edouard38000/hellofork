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
//!
//! Ticket #54: an Agent run never outlives HelloFork. The Agent runner records each live run in `agent_runs`
//! ([`record_agent_run`]); a run HelloFork didn't live to end (a crash, a force quit, where neither the run's
//! guard nor, on Windows, `kill_on_drop` ran) is ended at the next start by [`end_left_behind_runs`], before
//! [`fail_unfinished`] marks its job. On Unix a watchdog usually ends it first, when HelloFork dies. Recipe writes
//! a restart cut off are written again ([`cut_off_recipe_weeks`], `recipes::resume`); a Menu cut off stays
//! failed with Try again.

use std::collections::HashSet;

use sqlx::Row;

use crate::error::{CoreError, Result};
use crate::store::{Store, now};
use crate::types::*;

fn db(e: sqlx::Error) -> CoreError {
    CoreError::internal(format!("agent runs: {e}"))
}

/// Records a live Agent run (the Agent runner does, right after starting the CLI): its process (the leader of
/// its group on Unix) and that process's start time ([`process_started`]).
pub async fn record_agent_run(store: &Store, pid: u32, started: u64) -> Result<()> {
    sqlx::query("INSERT OR REPLACE INTO agent_runs (pid, started, recorded_at) VALUES (?, ?, ?)")
        .bind(i64::from(pid))
        .bind(i64::try_from(started).unwrap_or(i64::MAX))
        .bind(now())
        .execute(store.pool())
        .await
        .map_err(db)?;
    Ok(())
}

/// Drops a run's record once it has ended (only its own: a later run may have got the pid since).
pub(crate) async fn forget_agent_run(store: &Store, pid: u32, started: u64) -> Result<()> {
    sqlx::query("DELETE FROM agent_runs WHERE pid = ? AND started = ?")
        .bind(i64::from(pid))
        .bind(i64::try_from(started).unwrap_or(i64::MAX))
        .execute(store.pool())
        .await
        .map_err(db)?;
    Ok(())
}

/// The processes of the Agent runs recorded as live, oldest first.
pub async fn agent_runs(store: &Store) -> Result<Vec<u32>> {
    let rows = sqlx::query("SELECT pid FROM agent_runs ORDER BY recorded_at, pid")
        .fetch_all(store.pool())
        .await
        .map_err(db)?;
    Ok(rows
        .iter()
        .filter_map(|r| u32::try_from(r.get::<i64, _>("pid")).ok())
        .collect())
}

/// Ends every Agent run recorded as live, and forgets them all. Core runs it once, when it opens its store,
/// before [`fail_unfinished`]: no run of this process has started yet, so each one was left by an earlier one.
/// A recorded process still running with the start time it had is ended with its whole group; one whose pid now
/// belongs to a later process (another start time) is left alone; one already gone may have left processes in
/// its group, which are ended (a group id isn't reused while any of them lives). Returns how many were running.
pub async fn end_left_behind_runs(store: &Store) -> Result<usize> {
    let rows = sqlx::query("SELECT pid, started FROM agent_runs")
        .fetch_all(store.pool())
        .await
        .map_err(db)?;
    let mut ended = 0;
    for row in rows {
        let Ok(pid) = u32::try_from(row.get::<i64, _>("pid")) else {
            continue;
        };
        let started = row.get::<i64, _>("started");
        match process_started(pid) {
            Some(at) if i64::try_from(at).ok() == Some(started) => {
                kill_group(pid);
                kill_process(pid);
                ended += 1;
            }
            // The pid is another process's now: ours ended long ago, with its group.
            Some(_) => {}
            None => kill_group(pid),
        }
    }
    sqlx::query("DELETE FROM agent_runs")
        .execute(store.pool())
        .await
        .map_err(db)?;
    Ok(ended)
}

/// The weeks whose Recipe writes a restart cut off (unfinished `recipe` jobs), oldest first. Read before
/// [`fail_unfinished`] ends those jobs.
pub async fn cut_off_recipe_weeks(store: &Store) -> Result<Vec<WeekId>> {
    let mut seen = HashSet::new();
    Ok(store
        .unfinished_jobs()
        .await?
        .into_iter()
        .filter(|j| j.kind == JobKind::Recipe)
        .filter_map(|j| j.week)
        .filter(|w| seen.insert(w.clone()))
        .collect())
}

/// Everything a restart left, in order: the Agent runs still alive end, every unfinished job ends failed
/// ([`fail_unfinished`]). Returns the weeks whose Recipe writes were cut off, to write again.
pub async fn recover(store: &Store) -> Result<Vec<WeekId>> {
    end_left_behind_runs(store).await?;
    let weeks = cut_off_recipe_weeks(store).await?;
    fail_unfinished(store).await?;
    Ok(weeks)
}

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

// ---------- the processes of Agent runs ----------

/// SIGKILL to the process group led by `pid` (Unix; a no-op elsewhere).
pub(crate) fn kill_group(pid: u32) {
    #[cfg(unix)]
    if let Ok(pid) = i32::try_from(pid)
        && pid > 0
    {
        // SAFETY: kill(2) with a negative pid signals the process group we created; no memory is touched.
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
        }
    }
    #[cfg(not(unix))]
    let _ = pid;
}

/// A process's start time (seconds since the epoch), which tells a run HelloFork started from a later process
/// that got its pid; `None` when no such process is running (a zombie counts as gone).
pub(crate) fn process_started(pid: u32) -> Option<u64> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System};
    let pid = Pid::from_u32(pid);
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing(),
    );
    sys.process(pid)
        .filter(|p| p.status() != ProcessStatus::Zombie)
        .map(|p| p.start_time())
}

/// Ends the process `pid` itself (its group goes with [`kill_group`] on Unix).
pub(crate) fn kill_process(pid: u32) {
    #[cfg(unix)]
    if let Ok(pid) = i32::try_from(pid)
        && pid > 0
    {
        // SAFETY: kill(2) on one pid; no memory is touched.
        unsafe {
            libc::kill(pid, libc::SIGKILL);
        }
    }
    #[cfg(not(unix))]
    {
        use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
        let pid = Pid::from_u32(pid);
        let mut sys = System::new();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[pid]),
            true,
            ProcessRefreshKind::nothing(),
        );
        if let Some(p) = sys.process(pid) {
            p.kill();
        }
    }
}
