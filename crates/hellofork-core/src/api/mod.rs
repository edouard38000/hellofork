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
}

impl Core {
    pub fn new(config: CoreConfig) -> Self {
        Self { config }
    }

    pub fn config(&self) -> &CoreConfig {
        &self.config
    }
}
