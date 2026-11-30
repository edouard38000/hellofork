//! Cook mode's keep-awake on the desktop: the `keepawake` crate (macOS IOKit power assertion, Windows
//! `SetThreadExecutionState`, Linux the freedesktop screensaver inhibit over D-Bus). One guard for the app,
//! held while cook mode is open and dropped when it closes. On the phone the page keeps itself awake.

use std::sync::Mutex;

use crate::error::{CoreError, Result};

static AWAKE: Mutex<Option<keepawake::KeepAwake>> = Mutex::new(None);

/// Turns the keep-awake on (idempotent) or off.
pub fn set(on: bool) -> Result<()> {
    let mut guard = AWAKE
        .lock()
        .map_err(|_| CoreError::internal("keep-awake lock poisoned"))?;
    if !on {
        *guard = None;
        return Ok(());
    }
    if guard.is_none() {
        let awake = keepawake::Builder::default()
            .display(true)
            .idle(true)
            .reason("Cook mode is open")
            .app_name("HelloFork")
            .app_reverse_domain("app.hellofork")
            .create()
            .map_err(|e| CoreError::internal(format!("couldn't keep the screen awake: {e}")))?;
        *guard = Some(awake);
    }
    Ok(())
}

/// Whether the keep-awake is held.
pub fn is_on() -> bool {
    AWAKE.lock().map(|g| g.is_some()).unwrap_or(false)
}
