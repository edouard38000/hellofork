//! Order (ticket #10): the Agent fills the person's Instacart cart, or the person gets a Store list.
//!
//! - [`fill`]: the Fill List rules lifted from the earlier shopping tool's Cart Fill (`cart_fill.py`, ADR-0006): query
//!   cleaning, counts, the amounts to set by hand, one line per query.
//! - [`run`]: the Order job (cart check, the person's answer on a non-empty cart, the one cart write, the
//!   saved [`OrderResult`](crate::types::OrderResult)).
//! - [`links`]: Instacart search links for the Store list and the lines an Order missed.
//!
//! HelloFork never checks out or pays (ADR-003, ADR-004): the person opens the checkout link on Instacart.

pub mod fill;
pub mod links;
pub mod run;

pub use fill::{FillLine, FillSource, clean_query, fill_line, fill_list, query_of};
pub use links::{search_url, store_url};
pub use run::{
    CLAUDE_CART_TOOL, CartCheck, FillReport, ReportedAdd, checkout_or_store, fill_sources,
    order_result, store_list,
};
