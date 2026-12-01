//! The core API: one method per adapter method in `src/contract.ts`, 1:1, reached by name ("menu.getMenu")
//! through [`Core::call`]. The Tauri shell, the Phone companion server and `hellofork-dev` all go through
//! `call`, so adding a method never touches them.
//!
//! One module per service, each owned by its feature ticket. Every method starts as a stub returning
//! `not_built_yet`; a ticket fills in its own methods inside its own module.

mod agent;
mod cookbook;
mod jobs;
mod menu;
mod methods;
mod order;
mod phone;
mod recipe;
mod settings;
mod share;
mod similar;
mod video_import;

pub use methods::{DESKTOP_ONLY, METHOD_NAMES, allowed_on_phone};

use std::path::PathBuf;
use std::sync::Arc;

use tokio::sync::OnceCell;

use crate::error::Result;
use crate::store::Store;

/// Where the core keeps its data, and the media tools Video import runs.
#[derive(Debug, Clone, Default)]
pub struct CoreConfig {
    /// The app's data folder (the OS app-data folder in the desktop app; a temp folder in tests).
    pub data_dir: PathBuf,
    /// The yt-dlp binary (the desktop app's bundled sidecar). `None`: yt-dlp on PATH or in the usual install
    /// folders (Homebrew), for `hellofork-dev` and development.
    pub yt_dlp: Option<PathBuf>,
    /// The ffmpeg binary. `None`: `<data_dir>/bin/ffmpeg`, downloaded there on first use with `ffmpeg-sidecar`
    /// (the app ships no ffmpeg build of its own).
    pub ffmpeg: Option<PathBuf>,
    /// The built screens (`dist/`) the Phone companion serves. `None`: the copy embedded in the binary
    /// ([`crate::companion`]; read from the repo's `dist/` in debug builds).
    pub web_dist: Option<PathBuf>,
    /// The only folders the Agent CLIs are looked for in (tests put a fake Agent CLI there). `None`: PATH and
    /// the usual install folders ([`crate::agent::Finder::from_env`]).
    pub agent_dirs: Option<Vec<PathBuf>>,
}

impl CoreConfig {
    /// A config with this data folder and the default media tools.
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
            ..Self::default()
        }
    }
}

/// HelloFork's core. Cheap to share behind an `Arc`.
#[derive(Debug)]
pub struct Core {
    config: CoreConfig,
    store: OnceCell<Store>,
    // A field added here must be shared in `sibling` too (an `Arc`), or the Phone companion's core gets its own
    // copy and drifts from the desktop's.
    /// The running Phone companion server, shared with the core it serves ([`Core::sibling`]).
    pub(crate) phone: Arc<crate::companion::Slot>,
}

impl Core {
    pub fn new(config: CoreConfig) -> Self {
        Self {
            config,
            store: OnceCell::new(),
            phone: Arc::default(),
        }
    }

    /// A second handle on this core, sharing its opened store and Phone companion, for the companion server
    /// (which needs a core it owns, and `Core` is held by the shell without an `Arc`).
    pub(crate) fn sibling(&self, store: Store) -> Core {
        Self {
            config: self.config.clone(),
            store: OnceCell::new_with(Some(store)),
            phone: self.phone.clone(),
        }
    }

    pub fn config(&self) -> &CoreConfig {
        &self.config
    }

    /// The local store (`<data_dir>/hellofork.db`), opened on first use. Every service reads and writes
    /// the person's data through it. Opening it is HelloFork's start ([`crate::jobs`]): it ends the Agent runs
    /// an earlier HelloFork left running, fails the jobs a restart cut off, deletes the downloads they left, and
    /// in the background writes again the Recipes they were writing and turns the Phone companion back on if it
    /// was on at close.
    pub async fn store(&self) -> Result<&Store> {
        self.store
            .get_or_try_init(|| async {
                let store = Store::open(&self.config.data_dir).await?;
                let weeks = crate::jobs::recover(&store).await?;
                // Ticket #104: the Pexels key a person once saved has no use any more.
                let _ =
                    tokio::fs::remove_file(self.config.data_dir.join("secrets/pexels-key")).await;
                // Ticket #149: no frame is saved as a photo any more (#140); only that folder goes.
                let _ = tokio::fs::remove_dir_all(self.config.data_dir.join("photos")).await;
                // A Video import a restart cut off left its download behind; no import runs yet.
                let _ =
                    tokio::fs::remove_dir_all(self.config.data_dir.join(crate::video::WORK_DIR))
                        .await;
                if !weeks.is_empty() {
                    let runner = self.agent_runner_recording(Some(store.clone()));
                    let store = store.clone();
                    tokio::spawn(async move {
                        let _ = crate::recipes::resume(&store, &runner, &weeks).await;
                    });
                }
                if let Some(on) = crate::companion::saved(&self.config.data_dir) {
                    let core = self.sibling(store.clone());
                    let store = store.clone();
                    tokio::spawn(async move {
                        // At login the Wi-Fi often comes up after HelloFork: a few more tries.
                        for _ in 0..6 {
                            if core
                                .companion_resume(store.clone(), on.clone())
                                .await
                                .is_ok()
                            {
                                break;
                            }
                            tokio::time::sleep(std::time::Duration::from_secs(10)).await;
                        }
                    });
                }
                Ok(store)
            })
            .await
    }
}
