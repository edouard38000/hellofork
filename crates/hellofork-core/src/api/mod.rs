//! The core API: one method per adapter method in `src/contract.ts`, 1:1, reached by name ("menu.getMenu")
//! through [`Core::call`]. The Tauri shell, the Phone companion server and `hellofork-dev` all go through
//! `call`, so adding a method never touches them.
//!
//! One module per service, each owned by its feature ticket. Every method starts as a stub returning
//! `not_built_yet`; a ticket fills in its own methods inside its own module.

mod agent;
mod jobs;
mod menu;
mod methods;
mod order;
mod phone;
mod photos;
mod recipe;
mod settings;
mod video_import;

pub use methods::{DESKTOP_ONLY, METHOD_NAMES, allowed_on_phone};

use std::path::PathBuf;

use tokio::sync::OnceCell;

use crate::error::Result;
use crate::store::Store;

/// Where the core keeps its data.
#[derive(Debug, Clone)]
pub struct CoreConfig {
    /// The app's data folder (the OS app-data folder in the desktop app; a temp folder in tests).
    pub data_dir: PathBuf,
}

/// HelloFork's core. Cheap to share behind an `Arc`.
#[derive(Debug)]
pub struct Core {
    config: CoreConfig,
    store: OnceCell<Store>,
}

impl Core {
    pub fn new(config: CoreConfig) -> Self {
        Self {
            config,
            store: OnceCell::new(),
        }
    }

    pub fn config(&self) -> &CoreConfig {
        &self.config
    }

    /// The local store (`<data_dir>/hellofork.db`), opened on first use. Every service reads and writes
    /// the person's data through it. Opening it fails the jobs a restart cut off ([`crate::jobs`]).
    pub async fn store(&self) -> Result<&Store> {
        self.store
            .get_or_try_init(|| async {
                let store = Store::open(&self.config.data_dir).await?;
                crate::jobs::fail_unfinished(&store).await?;
                Ok(store)
            })
            .await
    }
}
