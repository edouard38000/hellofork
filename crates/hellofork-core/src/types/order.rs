use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{AgentKind, RecipeId, Timestamp, Unit, WeekId, WeekPriceEstimate};

/// The Instacart retailer that fills the cart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Store {
    /// Instacart's retailer slug ("costco"), or a slug of the typed name.
    pub id: String,
    pub name: String,
    pub logo_url: Option<String>,
    pub source: StoreSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StoreSource {
    /// Listed by the Agent from Instacart's retailers near the person.
    Instacart,
    /// Typed by the person (Agent without Instacart reach).
    Typed,
}

/// One Box line: an ingredient merged across the picked Recipes, scaled to the Plan's people.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BoxLine {
    /// Stable within the week ("garlic|clove").
    pub id: String,
    pub name: String,
    /// The line's icon, a name from the bundled icon set ("jar" when the core's table doesn't know the name).
    /// Worked out by the core from `name` (`crate::pictures::icon`).
    #[serde(default)]
    pub icon: String,
    /// `null` with `to_taste`.
    pub amount: Option<f64>,
    pub unit: Unit,
    /// The picked Recipes that use it.
    pub recipe_ids: Vec<RecipeId>,
    /// A Pantry item: shown, left out of the Order.
    pub pantry: bool,
    /// The person moved it between Pantry and the Order (overrides the staple list).
    pub pantry_set_by_you: bool,
    /// Ticked on the Box checklist (phone, in the shop).
    pub checked: bool,
    /// What Order searches Instacart for ("boneless skinless chicken breast").
    pub search_phrase: String,
    /// How many of the product to add (Cart Fill's count).
    pub count: u32,
    /// The amount to check by hand when one product isn't the whole need ("1.5 lb"), or none.
    pub needs: Option<String>,
    /// Ticket #107: what the line costs in whole packages (`crate::prices::line_cost`), Pantry or not, so a
    /// line moved to the Order adds its figure; `null` when HelloFork can't price it.
    #[serde(default)]
    pub price_usd: Option<f64>,
}

/// The week's Box (`Box` in TS and the JSON Schema; `Box` is taken in Rust): every ingredient of the picked Recipes. Order lines are the lines with `pantry: false`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[schemars(rename = "Box")]
pub struct WeekBox {
    pub week: WeekId,
    pub people: u8,
    pub recipe_ids: Vec<RecipeId>,
    pub lines: Vec<BoxLine>,
    /// Ticket #107: the Box's Price estimate, its non-Pantry lines in whole packages (`crate::prices::box_estimate`);
    /// `null` when none of them can be priced.
    #[serde(default)]
    pub price_estimate: Option<WeekPriceEstimate>,
}

/// The person's answer when the Instacart cart already has items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CartAnswer {
    /// Empty the cart, then add the Box.
    EmptyCart,
    /// Keep what's there and add the Box on top.
    KeepItems,
    /// Stop; nothing is written.
    Cancel,
}

/// The question an Order job asks (status `waiting_for_you`) before touching a non-empty cart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CartQuestion {
    pub item_count: u32,
    /// Up to 10 item names, for the dialog.
    pub items: Vec<String>,
}

/// The product the Agent put in the cart for a line, as Instacart named it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Product {
    pub name: String,
    /// "12 ct", "16 oz".
    pub size: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AddedLine {
    pub line_id: String,
    pub search_phrase: String,
    pub count: u32,
    pub product: Option<Product>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MissedLine {
    pub line_id: String,
    pub search_phrase: String,
    /// An Instacart search link, to add it by hand.
    pub search_url: String,
}

/// What an Order did (the Agent's report, never checked with Instacart). HelloFork never checks out or pays.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct OrderResult {
    pub id: String,
    pub week: WeekId,
    pub store: Store,
    pub agent: AgentKind,
    pub added: Vec<AddedLine>,
    pub not_found: Vec<MissedLine>,
    /// Found, but the product was already in the cart.
    pub already_in_cart: Vec<MissedLine>,
    /// The person said yes to emptying the cart first.
    pub cart_emptied: bool,
    /// False when the Agent stopped partway.
    pub complete: bool,
    /// Where the person reviews and pays on Instacart: the cart tool's checkout link when it was an https
    /// instacart.com link, else the Store's Instacart page. Always set by the core (null only in a result saved
    /// before #101, which `order.getResult` fills in on read).
    pub checkout_url: Option<String>,
    pub finished_at: Timestamp,
}

/// One line of the Store list (Agents without Instacart reach): one Instacart search link per Order line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct StoreListItem {
    pub line_id: String,
    pub name: String,
    /// "2 count", "1.5 lb".
    pub quantity_label: String,
    pub search_phrase: String,
    pub search_url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct StoreList {
    pub week: WeekId,
    pub store: Option<Store>,
    pub items: Vec<StoreListItem>,
}
