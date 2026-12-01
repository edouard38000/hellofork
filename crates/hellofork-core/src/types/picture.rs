use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A Recipe's picture, drawn by the screens from what the core decides here (`crate::pictures::dish`): its icons
/// on a plate over a background in the dish's colours. Worked out from the Recipe's title, subtitle and main
/// protein, and its main ingredients when those name no food (`crate::pictures::recipe_picture`); a card whose
/// Recipe is written shows that Recipe's picture, and the same Recipe always draws the same one.
/// No photo and no network call (ticket #104).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DishPicture {
    /// 1 to 4 icon names from the bundled set (`src/assets/icons/<name>.svg`), the first drawn biggest: the dish
    /// itself when the title names one ("taco", "soup"), then its main ingredients, each a food the recipe names.
    /// `["plate"]` only when nothing the recipe names is known.
    pub icons: Vec<String>,
    /// The background colour, "#rrggbb": a light tint of the first ingredient's colour.
    pub background: String,
    /// The plate's rim colour, "#rrggbb": the next ingredient's colour.
    pub accent: String,
    /// How far the icons are turned around the plate, 0 to 359 degrees, from the title and subtitle, so two
    /// recipes with the same ingredients still look different.
    pub turn: u16,
}
