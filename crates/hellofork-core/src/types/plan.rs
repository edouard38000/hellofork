use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// a meal-kit service's plan preferences (the Plan picker's cards). Up to 6 can be combined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Preference {
    MeatAndVeggies,
    Veggie,
    FamilyFriendly,
    FitAndWholesome,
    QuickAndEasy,
    Pescatarian,
    CalorieSmart,
    HighProtein,
    CarbSmart,
    Mediterranean,
}

/// The nine major US food allergens (FALCPA + FASTER Act).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Allergen {
    Milk,
    Eggs,
    Fish,
    Shellfish,
    TreeNuts,
    Peanuts,
    Wheat,
    Soy,
    Sesame,
}

/// What the person picks before the Menu: preferences, people, recipes per week and anything to avoid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// 1 to 6 preferences, in the order picked.
    pub preferences: Vec<Preference>,
    /// Servings per recipe: 2, 3, 4 or 6.
    pub people: u8,
    /// 2 to 6.
    pub recipes_per_week: u8,
    /// Allergens the Agent must never use.
    pub avoid_allergens: Vec<Allergen>,
    /// Dislikes and diet rules in the person's words ("cilantro", "pork", "no mushrooms").
    pub avoid_ingredients: Vec<String>,
    /// Anything else for the Agent ("kids are 4 and 7"). May be empty.
    pub notes: String,
}
