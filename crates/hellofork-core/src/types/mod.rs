//! The contract's data types: the Rust mirror of `src/contract.ts`, named after `GLOSSARY.md`.
//!
//! JSON rules (the same on both sides): field names camelCase, enum values snake_case, optional values are
//! `null` (never left out), times are RFC 3339 strings, a week is an ISO week id ("2026-W49").
//! `src/data/fixtures/*.json` is parsed by both a Rust test and a TS test, so the two sides can't drift.

mod agent;
mod cookbook;
mod job;
mod menu;
mod order;
mod phone;
mod picture;
mod plan;
mod price;
mod recipe;
mod settings;

pub use agent::*;
pub use cookbook::*;
pub use job::*;
pub use menu::*;
pub use order::*;
pub use phone::*;
pub use picture::*;
pub use plan::*;
pub use price::*;
pub use recipe::*;
pub use settings::*;

/// A Recipe's id, e.g. "r_7f3a".
pub type RecipeId = String;
/// An ISO week, e.g. "2026-W49". Weeks start on Monday.
pub type WeekId = String;
/// An RFC 3339 timestamp, e.g. "2026-11-30T18:04:00Z".
pub type Timestamp = String;
