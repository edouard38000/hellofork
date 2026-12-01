//! The core's integration tests, built and linked as one test binary (`it`) instead of one per file: on the CI
//! runner each binary took 0.5-0.8 GB to link with debug info, and ~16 of them at once swapped the machine (ticket
//! #87). One module per former `tests/<name>.rs`, so a test is `<module>::<test>` and `cargo test -p hellofork-core
//! <name>` still filters by name. `tests/whole_flow.rs` stays a binary of its own: it sets proxy variables for the
//! whole process.

#[path = "../common/mod.rs"]
mod common;

mod add_to_box;
mod agent_runner;
mod allergens;
mod companion;
mod contract;
mod cookbook;
mod demo;
mod edge_states;
mod fill_list_covers_the_box;
mod goals;
mod menu;
mod nutrition;
mod order;
mod ordered;
mod past_weeks;
mod pictures;
mod prices;
mod recipe_text;
mod recipes;
mod scaling;
mod scaling_cases;
mod shopping;
mod similar;
mod step_pictures;
mod storage;
mod video_import;
mod week_box;
