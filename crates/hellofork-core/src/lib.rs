//! HelloFork's core: the contract types, the core API and (as tickets land) all of HelloFork's logic.
//! No Tauri dependency: it builds and tests on Linux and macOS alike.

pub mod agent;
pub mod allergens;
pub mod api;
pub mod companion;
pub mod cookbook;
pub mod error;
pub mod goals;
pub mod jobs;
pub mod menu;
pub mod nutrition;
pub mod order;
pub mod past_weeks;
pub mod pictures;
pub mod prices;
pub mod recipes;
pub mod schema;
pub mod secret_file;
pub mod shopping;
pub mod similar;
pub mod store;
pub mod types;
pub mod video;
pub mod weeks;

pub use api::{Core, CoreConfig};
pub use error::{CoreError, ErrorCode, Result};
pub use store::Store;
