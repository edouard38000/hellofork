use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A Recipe's Price estimate (ticket #107): what one serving probably costs at the Store, worked out by the core
/// from bundled public US average prices (`crate::prices`), never read from Instacart. Pantry items are left out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PriceEstimate {
    /// US dollars per serving, to the cent: the ingredients used, prorated (amount used × price per unit).
    pub per_serving_usd: f64,
    /// Some ingredient HelloFork can't price is left out of the figure: screens say "partial estimate".
    pub partial: bool,
}

/// A week's Price estimate (ticket #107): the Box's, or the Plan's typical week.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WeekPriceEstimate {
    /// US dollars for the week, to the cent. For a Box: whole packages of its non-Pantry lines.
    pub total_usd: f64,
    /// `total_usd` ÷ (people × recipes), to the cent.
    pub per_serving_usd: f64,
    /// Some line HelloFork can't price is left out of the total: screens say "partial estimate".
    pub partial: bool,
}
