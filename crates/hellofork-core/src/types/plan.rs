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
    /// How the person eats, or `None` when they haven't said (Plans saved before ticket #57 load as `None`).
    #[serde(default)]
    pub diet: Option<Diet>,
    /// Cuisines, proteins and dish types the person likes or dislikes (empty lists when they haven't said).
    #[serde(default)]
    pub tastes: Tastes,
    /// Up to 3 goals for the week's dinners, in the order picked (empty when skipped; Plans saved before ticket
    /// #106 load empty). The Agent's Menu prompt steers toward them.
    #[serde(default)]
    pub goals: Vec<Goal>,
    /// Up to 3 nutrition goals, in the order picked (empty when skipped, and for Plans saved before ticket #106).
    /// A Menu card wears a badge for each one its written Recipe meets (`crate::goals`).
    #[serde(default)]
    pub nutrition_goals: Vec<NutritionGoal>,
}

/// What the person wants from their dinners (the Plan picker's goals step, HelloFork's own list). Up to 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    EatHealthier,
    SaveMoney,
    SaveTime,
    TryNewCuisines,
    CookAsAFamily,
    WasteLessFood,
}

/// A nutrition target the person cooks toward (the Plan picker's nutrition-goals step). Up to 3. Each has a
/// fixed per-serving threshold in the core (`crate::goals`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NutritionGoal {
    HighProtein,
    CalorieSmart,
    LowerCarb,
    HighFiber,
    LowerSodium,
}

impl Plan {
    /// The tastes rules: no taste in both lists, none twice, and only liked proteins the diet offers
    /// ([`Diet::proteins`]); disliking one it already excludes is harmless. Returns the problem in words.
    pub fn check_tastes(&self) -> Result<(), String> {
        let mut seen = std::collections::HashSet::new();
        for t in self.tastes.likes.iter().chain(&self.tastes.dislikes) {
            if !seen.insert(*t) {
                return Err(
                    if self.tastes.likes.contains(t) && self.tastes.dislikes.contains(t) {
                        format!("{} is both liked and disliked", t.label())
                    } else {
                        format!("{} is listed twice", t.label())
                    },
                );
            }
            if let Taste::Protein(p) = t
                && self.tastes.likes.contains(t)
                && !self.diet.unwrap_or_default().allows(*p)
            {
                return Err(format!(
                    "{} isn't a protein a {} plan offers",
                    p.label(),
                    self.diet.unwrap_or_default().label()
                ));
            }
        }
        Ok(())
    }
}

/// How the person eats: one choice; picking another replaces it. Decides which proteins the Plan offers.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Diet {
    /// Meat, fish and plants.
    #[default]
    Everything,
    /// Mostly plants, some meat and fish.
    Flexitarian,
    /// Fish and seafood, no meat.
    Pescatarian,
    /// No meat, no fish.
    Vegetarian,
}

impl Diet {
    pub const ALL: [Diet; 4] = [
        Diet::Everything,
        Diet::Flexitarian,
        Diet::Pescatarian,
        Diet::Vegetarian,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Diet::Everything => "everything",
            Diet::Flexitarian => "flexitarian",
            Diet::Pescatarian => "pescatarian",
            Diet::Vegetarian => "vegetarian",
        }
    }

    /// The diet as a rule for the Agent, after "the person".
    pub fn rule(self) -> &'static str {
        match self {
            Diet::Everything => "eats everything: meat, fish and vegetarian dishes",
            Diet::Flexitarian => {
                "is flexitarian: mostly vegetarian dishes, with meat or fish on a few cards only"
            }
            Diet::Pescatarian => {
                "is pescatarian: fish, seafood and vegetarian dishes, never meat or poultry"
            }
            Diet::Vegetarian => "is vegetarian: never meat, poultry, fish or seafood",
        }
    }

    /// Whether this diet eats `p`.
    pub fn allows(self, p: Protein) -> bool {
        match self {
            Diet::Everything | Diet::Flexitarian => true,
            Diet::Pescatarian => p.is_plant() || matches!(p, Protein::Fish | Protein::Shellfish),
            Diet::Vegetarian => p.is_plant(),
        }
    }

    /// The protein options this diet offers, in display order.
    pub fn proteins(self) -> Vec<Protein> {
        Protein::ALL
            .into_iter()
            .filter(|p| self.allows(*p))
            .collect()
    }
}

/// A cuisine the person can like or dislike (HelloFork's own list).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Cuisine {
    American,
    Mexican,
    Italian,
    Mediterranean,
    MiddleEastern,
    Indian,
    Chinese,
    Japanese,
    Korean,
    Thai,
}

impl Cuisine {
    pub const ALL: [Cuisine; 10] = [
        Cuisine::American,
        Cuisine::Mexican,
        Cuisine::Italian,
        Cuisine::Mediterranean,
        Cuisine::MiddleEastern,
        Cuisine::Indian,
        Cuisine::Chinese,
        Cuisine::Japanese,
        Cuisine::Korean,
        Cuisine::Thai,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Cuisine::American => "American",
            Cuisine::Mexican => "Mexican",
            Cuisine::Italian => "Italian",
            Cuisine::Mediterranean => "Mediterranean",
            Cuisine::MiddleEastern => "Middle Eastern",
            Cuisine::Indian => "Indian",
            Cuisine::Chinese => "Chinese",
            Cuisine::Japanese => "Japanese",
            Cuisine::Korean => "Korean",
            Cuisine::Thai => "Thai",
        }
    }

    /// Words a card's title uses when it names this cuisine.
    pub fn words(self) -> &'static [&'static str] {
        match self {
            Cuisine::American => &["american"],
            Cuisine::Mexican => &["mexican"],
            Cuisine::Italian => &["italian"],
            Cuisine::Mediterranean => &["mediterranean", "greek"],
            Cuisine::MiddleEastern => &["middle eastern", "lebanese"],
            Cuisine::Indian => &["indian"],
            Cuisine::Chinese => &["chinese"],
            Cuisine::Japanese => &["japanese"],
            Cuisine::Korean => &["korean"],
            Cuisine::Thai => &["thai"],
        }
    }
}

/// A protein the person can like or dislike (HelloFork's own list). Which ones a Plan offers depends on its diet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Protein {
    Chicken,
    Turkey,
    Beef,
    Pork,
    Lamb,
    Fish,
    Shellfish,
    Tofu,
    Tempeh,
    BeansAndLentils,
}

impl Protein {
    pub const ALL: [Protein; 10] = [
        Protein::Chicken,
        Protein::Turkey,
        Protein::Beef,
        Protein::Pork,
        Protein::Lamb,
        Protein::Fish,
        Protein::Shellfish,
        Protein::Tofu,
        Protein::Tempeh,
        Protein::BeansAndLentils,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Protein::Chicken => "chicken",
            Protein::Turkey => "turkey",
            Protein::Beef => "beef",
            Protein::Pork => "pork",
            Protein::Lamb => "lamb",
            Protein::Fish => "fish",
            Protein::Shellfish => "shellfish",
            Protein::Tofu => "tofu",
            Protein::Tempeh => "tempeh",
            Protein::BeansAndLentils => "beans and lentils",
        }
    }

    /// A plant protein (the only kind a vegetarian Plan offers).
    pub fn is_plant(self) -> bool {
        matches!(
            self,
            Protein::Tofu | Protein::Tempeh | Protein::BeansAndLentils
        )
    }

    /// Words a card's title or main protein uses for this protein ("salmon" is fish).
    pub fn words(self) -> &'static [&'static str] {
        match self {
            Protein::Chicken => &["chicken"],
            Protein::Turkey => &["turkey"],
            Protein::Beef => &["beef", "steak", "brisket", "short rib"],
            Protein::Pork => &[
                "pork",
                "bacon",
                "ham",
                "prosciutto",
                "pancetta",
                "chorizo",
                "carnitas",
            ],
            Protein::Lamb => &["lamb"],
            Protein::Fish => &[
                "fish",
                "salmon",
                "cod",
                "tilapia",
                "tuna",
                "trout",
                "halibut",
                "haddock",
                "snapper",
                "sea bass",
                "mahi mahi",
            ],
            Protein::Shellfish => &[
                "shellfish",
                "shrimp",
                "prawn",
                "scallop",
                "crab",
                "lobster",
                "mussel",
                "clam",
                "squid",
            ],
            Protein::Tofu => &["tofu"],
            Protein::Tempeh => &["tempeh"],
            Protein::BeansAndLentils => &["bean", "lentil", "chickpea"],
        }
    }
}

/// A kind of dish the person can like or dislike (HelloFork's own list).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DishType {
    Bowls,
    Pasta,
    TacosAndWraps,
    Curries,
    StirFries,
    SoupsAndStews,
    Salads,
    BurgersAndSandwiches,
    PizzaAndFlatbreads,
    SheetPanDinners,
}

impl DishType {
    pub const ALL: [DishType; 10] = [
        DishType::Bowls,
        DishType::Pasta,
        DishType::TacosAndWraps,
        DishType::Curries,
        DishType::StirFries,
        DishType::SoupsAndStews,
        DishType::Salads,
        DishType::BurgersAndSandwiches,
        DishType::PizzaAndFlatbreads,
        DishType::SheetPanDinners,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DishType::Bowls => "bowls",
            DishType::Pasta => "pasta",
            DishType::TacosAndWraps => "tacos and wraps",
            DishType::Curries => "curries",
            DishType::StirFries => "stir-fries",
            DishType::SoupsAndStews => "soups and stews",
            DishType::Salads => "salads",
            DishType::BurgersAndSandwiches => "burgers and sandwiches",
            DishType::PizzaAndFlatbreads => "pizza and flatbreads",
            DishType::SheetPanDinners => "sheet-pan dinners",
        }
    }

    /// Words a card's title uses for this kind of dish.
    pub fn words(self) -> &'static [&'static str] {
        match self {
            DishType::Bowls => &["bowl"],
            DishType::Pasta => &[
                "pasta",
                "penne",
                "spaghetti",
                "linguine",
                "fettuccine",
                "rigatoni",
                "orzo",
                "gnocchi",
                "lasagna",
            ],
            DishType::TacosAndWraps => &[
                "taco",
                "burrito",
                "wrap",
                "quesadilla",
                "fajita",
                "enchilada",
            ],
            DishType::Curries => &["curry", "curries"],
            DishType::StirFries => &["stir fry", "stir fries"],
            DishType::SoupsAndStews => &["soup", "stew", "chowder"],
            DishType::Salads => &["salad"],
            DishType::BurgersAndSandwiches => {
                &["burger", "sandwich", "sandwiches", "panini", "slider"]
            }
            DishType::PizzaAndFlatbreads => &["pizza", "flatbread"],
            DishType::SheetPanDinners => &["sheet pan", "traybake"],
        }
    }
}

/// One option on the Plan's like / dislike lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", content = "option", rename_all = "snake_case")]
pub enum Taste {
    Cuisine(Cuisine),
    Protein(Protein),
    DishType(DishType),
}

impl Taste {
    pub fn label(self) -> &'static str {
        match self {
            Taste::Cuisine(c) => c.label(),
            Taste::Protein(p) => p.label(),
            Taste::DishType(d) => d.label(),
        }
    }

    pub fn words(self) -> &'static [&'static str] {
        match self {
            Taste::Cuisine(c) => c.words(),
            Taste::Protein(p) => p.words(),
            Taste::DishType(d) => d.words(),
        }
    }
}

/// What the person likes (favoured on the Menu) and dislikes (never served). A taste is on one list at most.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Tastes {
    pub likes: Vec<Taste>,
    pub dislikes: Vec<Taste>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn plan(diet: Option<Diet>, likes: Vec<Taste>, dislikes: Vec<Taste>) -> Plan {
        Plan {
            preferences: vec![Preference::QuickAndEasy],
            people: 2,
            recipes_per_week: 3,
            avoid_allergens: vec![],
            avoid_ingredients: vec![],
            notes: String::new(),
            diet,
            tastes: Tastes { likes, dislikes },
            goals: vec![],
            nutrition_goals: vec![],
        }
    }

    #[test]
    fn a_plan_saved_before_tastes_loads_with_none() {
        let old = json!({
            "preferences": ["veggie"],
            "people": 2,
            "recipesPerWeek": 3,
            "avoidAllergens": [],
            "avoidIngredients": [],
            "notes": ""
        });
        let p: Plan = serde_json::from_value(old).unwrap();
        assert_eq!(p.diet, None);
        assert_eq!(p.tastes, Tastes::default());
        assert!(p.goals.is_empty() && p.nutrition_goals.is_empty());
        let back = serde_json::to_value(&p).unwrap();
        assert_eq!(back["diet"], json!(null), "written as null, never left out");
        assert_eq!(back["tastes"], json!({"likes": [], "dislikes": []}));
        assert_eq!(back["goals"], json!([]));
        assert_eq!(back["nutritionGoals"], json!([]));
    }

    #[test]
    fn a_taste_is_kind_and_option() {
        let t = Taste::DishType(DishType::TacosAndWraps);
        assert_eq!(
            serde_json::to_value(t).unwrap(),
            json!({"kind": "dish_type", "option": "tacos_and_wraps"})
        );
        let back: Taste =
            serde_json::from_value(json!({"kind": "protein", "option": "beans_and_lentils"}))
                .unwrap();
        assert_eq!(back, Taste::Protein(Protein::BeansAndLentils));
    }

    #[test]
    fn a_taste_is_on_one_list_once() {
        let thai = Taste::Cuisine(Cuisine::Thai);
        assert!(plan(None, vec![thai], vec![]).check_tastes().is_ok());
        let both = plan(None, vec![thai], vec![thai]).check_tastes();
        assert_eq!(both.unwrap_err(), "Thai is both liked and disliked");
        let twice = plan(None, vec![], vec![thai, thai]).check_tastes();
        assert_eq!(twice.unwrap_err(), "Thai is listed twice");
    }

    #[test]
    fn protein_options_follow_the_diet() {
        let plants = [Protein::Tofu, Protein::Tempeh, Protein::BeansAndLentils];
        assert_eq!(Diet::Vegetarian.proteins(), plants);
        assert_eq!(
            Diet::Pescatarian.proteins(),
            [
                Protein::Fish,
                Protein::Shellfish,
                Protein::Tofu,
                Protein::Tempeh,
                Protein::BeansAndLentils
            ]
        );
        assert_eq!(Diet::Everything.proteins(), Protein::ALL);
        assert_eq!(Diet::Flexitarian.proteins(), Protein::ALL);

        let chicken = Taste::Protein(Protein::Chicken);
        let veg = plan(Some(Diet::Vegetarian), vec![chicken], vec![]);
        assert_eq!(
            veg.check_tastes().unwrap_err(),
            "chicken isn't a protein a vegetarian plan offers"
        );
        let tofu = Taste::Protein(Protein::Tofu);
        assert!(
            plan(Some(Diet::Vegetarian), vec![tofu], vec![])
                .check_tastes()
                .is_ok()
        );
        let fish = Taste::Protein(Protein::Fish);
        assert!(
            plan(Some(Diet::Pescatarian), vec![fish], vec![])
                .check_tastes()
                .is_ok()
        );
        assert!(plan(None, vec![chicken], vec![]).check_tastes().is_ok());
        // Disliking a protein the diet already excludes is harmless.
        let veg = plan(Some(Diet::Vegetarian), vec![], vec![chicken]);
        assert!(veg.check_tastes().is_ok());
    }
}
