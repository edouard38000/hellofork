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

// ----- ticket #148: Step pictures
/// A Step's picture, drawn by the screens from what the core decides here (`crate::pictures::step_picture`): the tool
/// or action the step names, drawn largest, with up to 3 of the step's own ingredients in or beside it. Worked out
/// from the step's title, text and `ingredientIds` with no Agent call and no network, so the same Step always draws
/// the same picture. A step that names neither a tool nor a known ingredient has none (never the generic jar).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StepPicture {
    /// A tool ("frying_pan", "pot", "oven", "cutting_board"…, an icon name from the bundled set) drawn largest,
    /// with the step's ingredients in or beside it.
    Tool {
        /// The tool's icon name.
        tool: String,
        /// A small icon on the tool's corner for the action ("knife" on the board, "fire" for a sear, "steam" for
        /// a steamer, "timer" to rest or marinate, "spoon" to stir), or `null`.
        mark: Option<String>,
        /// Up to 3 icon names of the step's own ingredients: proteins first, flavours last.
        ingredients: Vec<String>,
    },
    /// A step that names ingredients but no tool ("Season to taste"): just those ingredients' icons, 1 to 3.
    Ingredients { ingredients: Vec<String> },
    /// A "Serve" or "Plate" step: the screens draw the Recipe's own Dish picture.
    Dish,
}
// ----- end ticket #148
