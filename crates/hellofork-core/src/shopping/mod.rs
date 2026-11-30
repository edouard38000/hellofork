//! The Box's logic, ported to Rust from the earlier shopping tool (Python, `src/shopping_list.py` and `src/search_terms.py`,
//! English and US units only): ingredient-line parsing and unit normalisation ([`units`]), names and options
//! ([`names`]), Pantry (Staple) detection ([`staples`]), Instacart search phrases ([`search`]) and the merged,
//! scaled week's Box ([`build`]).
//!
//! Why a port and not a crate: the `cooklang` crate's unit converter converts between its own bundled units
//! inside its own recipe model (and pulls a code-generating build), and has none of the name, option, Staple and
//! merge rules; the `parse-ingredient` npm package parses lines in the front end, where HelloFork keeps no logic.
//! The rules below are the earlier shopping tool's, tested in production on real US recipe sites.

pub mod build;
pub mod names;
pub mod search;
pub mod staples;
pub mod units;

pub use build::{BoxMarks, amount_label, build_box, kitchen_number};
pub use names::{clean_name, fold_accents, normalise_name};
pub use search::{product_name, search_terms};
pub use staples::{DEFAULT_STAPLES, is_staple};
pub use units::{
    Dimension, Measure, canonical_unit, dimension_of, parse_amount, parse_ingredient_line,
    parse_quantity, parse_size, to_measure,
};
