//! Goals and nutrition goals (ticket #106): what each goal asks of the Agent's Menu, and which nutrition goals a
//! Recipe meets, from the core's own per-serving nutrition (`crate::nutrition`, ticket #105).
//!
//! Thresholds, per serving (one dinner):
//! - Calorie smart: 650 kcal or less (HelloFork's Under 650 Calories tag).
//! - High protein: 30 g or more.
//! - Lower carb: carbohydrate under 45% of the dish's energy, the floor of the Acceptable Macronutrient
//!   Distribution Range for carbohydrate (45–65% of energy) in the US Dietary Reference Intakes.
//! - High fiber: a third of a day's Adequate Intake or more. The AI is 14 g per 1,000 kcal; at the 2,000 kcal
//!   reference day that is 28 g, so 28 / 3 ≈ 9.3 g for one of three meals: 10 g as whole grams.
//! - Lower sodium: a third of a day's Chronic Disease Risk Reduction intake or less: 2,300 mg / 3 ≈ 766.7 mg,
//!   so 766 mg as whole milligrams.
//!
//! Sources: National Academies of Sciences, Engineering, and Medicine (NASEM), "Dietary Reference Intakes for
//! Energy, Carbohydrate, Fiber, Fat, Fatty Acids, Cholesterol, Protein, and Amino Acids" (2002/2005), the AMDR
//! and fiber AI; and NASEM, "Dietary Reference Intakes for Sodium and Potassium" (2019), the sodium CDRR. Both
//! are summarised in the NIH Office of Dietary Supplements' DRI tables (ods.od.nih.gov/HealthInformation/nutrientrecommendations.aspx).
//!
//! Figures with a threshold of their own are compared as the badge shows them (whole numbers), so a badge never
//! reads "30 g" on a dish that misses a 30 g threshold, nor the other way round. Lower carb compares the raw
//! share, since its badge shows grams, not the share. A Recipe without energy (all zeros, nothing counted) gets
//! no badge at all.

use crate::types::{Goal, GoalBadge, Nutrition, NutritionGoal, Plan};

/// Calorie smart: at most this many kcal per serving.
pub const CALORIE_SMART_KCAL: f64 = 650.0;
/// High protein: at least this many grams per serving.
pub const HIGH_PROTEIN_G: f64 = 30.0;
/// Lower carb: carbohydrate's share of energy stays under this (the AMDR's floor for carbohydrate).
pub const LOWER_CARB_SHARE: f64 = 0.45;
/// Energy in one gram of carbohydrate (Atwater), in kcal.
const CARB_KCAL_PER_G: f64 = 4.0;
/// High fiber: at least a third of the 28 g Adequate Intake (14 g / 1,000 kcal at 2,000 kcal), as whole grams.
pub const HIGH_FIBER_G: f64 = 10.0;
/// Lower sodium: at most a third of the 2,300 mg Chronic Disease Risk Reduction intake, as whole milligrams.
pub const LOWER_SODIUM_MG: f64 = 766.0;

impl NutritionGoal {
    pub const ALL: [NutritionGoal; 5] = [
        NutritionGoal::HighProtein,
        NutritionGoal::CalorieSmart,
        NutritionGoal::LowerCarb,
        NutritionGoal::HighFiber,
        NutritionGoal::LowerSodium,
    ];

    pub fn label(self) -> &'static str {
        match self {
            NutritionGoal::HighProtein => "High protein",
            NutritionGoal::CalorieSmart => "Calorie smart",
            NutritionGoal::LowerCarb => "Lower carb",
            NutritionGoal::HighFiber => "High fiber",
            NutritionGoal::LowerSodium => "Lower sodium",
        }
    }

    /// The target in words, for the Agent ("30 g or more protein per serving").
    pub fn target(self) -> &'static str {
        match self {
            NutritionGoal::HighProtein => "30 g or more protein per serving",
            NutritionGoal::CalorieSmart => "650 kcal or less per serving",
            NutritionGoal::LowerCarb => "carbohydrate under 45% of the dish's calories",
            NutritionGoal::HighFiber => "10 g or more fiber per serving",
            NutritionGoal::LowerSodium => "766 mg or less sodium per serving",
        }
    }

    /// The badge when a dish with this per-serving `n` meets the goal, else `None` (also when the figure it
    /// needs is missing: zero energy or a value that isn't a number).
    pub fn badge(self, n: &Nutrition) -> Option<GoalBadge> {
        // No energy means nothing was counted: a zero there says nothing about protein, fiber or sodium either.
        if !(n.energy_kcal.is_finite() && n.energy_kcal >= 1.0) {
            return None;
        }
        let whole = |v: f64| v.is_finite().then(|| v.round());
        let text = match self {
            NutritionGoal::HighProtein => {
                let g = whole(n.protein_g)?;
                (g >= HIGH_PROTEIN_G).then(|| format!("{g} g"))
            }
            NutritionGoal::CalorieSmart => {
                let kcal = whole(n.energy_kcal)?;
                (1.0..=CALORIE_SMART_KCAL)
                    .contains(&kcal)
                    .then(|| format!("{kcal} kcal"))
            }
            NutritionGoal::LowerCarb => {
                let (kcal, carbs) = (n.energy_kcal, n.carbohydrate_g);
                let known = kcal.is_finite() && carbs.is_finite() && kcal >= 1.0 && carbs >= 0.0;
                (known && carbs * CARB_KCAL_PER_G < LOWER_CARB_SHARE * kcal)
                    .then(|| format!("{} g carbs", carbs.round()))
            }
            NutritionGoal::HighFiber => {
                let g = whole(n.dietary_fiber_g)?;
                (g >= HIGH_FIBER_G).then(|| format!("{g} g fiber"))
            }
            NutritionGoal::LowerSodium => {
                let mg = whole(n.sodium_mg)?;
                (0.0..=LOWER_SODIUM_MG)
                    .contains(&mg)
                    .then(|| format!("{mg} mg sodium"))
            }
        }?;
        Some(GoalBadge {
            goal: self,
            text: format!("{} · {text}", self.label()),
        })
    }
}

/// Every nutrition goal `n` meets, in [`NutritionGoal::ALL`]'s order.
pub fn badges(n: &Nutrition) -> Vec<GoalBadge> {
    NutritionGoal::ALL
        .iter()
        .filter_map(|g| g.badge(n))
        .collect()
}

/// The badges a card wears (ticket #142): the Plan's nutrition goals that per-serving `n` meets, in the Plan's order.
pub fn plan_badges(n: &Nutrition, goals: &[NutritionGoal]) -> Vec<GoalBadge> {
    for_plan(&badges(n), goals)
}

/// `badges` kept to the Plan's nutrition goals, in the Plan's order.
pub fn for_plan(badges: &[GoalBadge], goals: &[NutritionGoal]) -> Vec<GoalBadge> {
    goals
        .iter()
        .filter_map(|g| badges.iter().find(|b| b.goal == *g).cloned())
        .collect()
}

impl Goal {
    pub const ALL: [Goal; 6] = [
        Goal::EatHealthier,
        Goal::SaveMoney,
        Goal::SaveTime,
        Goal::TryNewCuisines,
        Goal::CookAsAFamily,
        Goal::WasteLessFood,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Goal::EatHealthier => "Eat healthier",
            Goal::SaveMoney => "Save money",
            Goal::SaveTime => "Save time",
            Goal::TryNewCuisines => "Try new cuisines",
            Goal::CookAsAFamily => "Cook as a family",
            Goal::WasteLessFood => "Waste less food",
        }
    }

    /// What the goal asks of the Menu, as a rule for the Agent.
    pub fn rule(self) -> &'static str {
        match self {
            Goal::EatHealthier => {
                "plenty of vegetables, whole grains and lean proteins, with lighter sauces and less frying"
            }
            Goal::SaveMoney => {
                "build cards on cheaper ingredients (chicken thighs, ground meat, eggs, beans and lentils, rice, \
                 pasta, potatoes, seasonal vegetables), few premium cuts or seafood, and fresh ingredients shared \
                 across cards"
            }
            Goal::SaveTime => {
                "more quick cards (25 minutes or less), one-pan dishes and little chopping"
            }
            Goal::TryNewCuisines => {
                "a wider spread of cuisines than usual, including a few dishes they may not have cooked before"
            }
            Goal::CookAsAFamily => {
                "kid-friendly dishes with simple steps others at home can help with (assembling, mixing, topping)"
            }
            Goal::WasteLessFood => {
                "share fresh ingredients across cards (one bunch of herbs, one bag of spinach) so little is left over"
            }
        }
    }
}

/// The Plan's goals as prompt rule lines ("- Their goals: ..."), or nothing when it has none.
pub fn prompt_lines(plan: &Plan) -> String {
    let mut lines = Vec::new();
    if !plan.goals.is_empty() {
        let goals: Vec<String> = plan
            .goals
            .iter()
            .map(|g| format!("{} ({})", g.label(), g.rule()))
            .collect();
        lines.push(format!(
            "- Steer the week toward their goals: {}.",
            goals.join("; ")
        ));
    }
    if !plan.nutrition_goals.is_empty() {
        let goals: Vec<String> = plan
            .nutrition_goals
            .iter()
            .map(|g| format!("{} ({})", g.label(), g.target()))
            .collect();
        lines.push(format!(
            "- Their nutrition goals: {}. Write most cards to meet them, and set \"calories\" to match.",
            goals.join("; ")
        ));
    }
    lines.join("\n")
}

/// The Plan's goals and nutrition goals in words, for the Plan lines of a prompt.
pub fn labels<T: Copy>(items: &[T], label: fn(T) -> &'static str) -> String {
    if items.is_empty() {
        "none".to_string()
    } else {
        items
            .iter()
            .map(|g| label(*g))
            .collect::<Vec<_>>()
            .join(", ")
    }
}
