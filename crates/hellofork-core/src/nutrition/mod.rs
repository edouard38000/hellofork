//! Nutrition from ingredients (ticket #105): the core works out a Recipe's per-serving Nutrition itself, from its
//! ingredient amounts and a table bundled with the app, and keeps the Agent's figures only as a labelled fallback.
//!
//! The table (`data/usda-nutrition.tsv`) is trimmed from USDA FoodData Central, SR Legacy and Foundation Foods
//! (public domain, CC0): the nine `Nutrition` nutrients per 100 g and portion gram weights, for the foods
//! [`names::NAMES`] maps ingredient names to. `data/USDA.md` names the source files and how to rebuild it
//! ([`build`]).
//!
//! Matching ([`food_for`]): the name is split into words the way the allergen table does it
//! ([`crate::allergens::words`]: lowercase, accents folded, each word singular), then read left to right taking
//! the longest [`names::NAMES`] phrase at each word. A name is known when exactly one phrase matches and every
//! other word is a number or in [`names::NEUTRAL`]; anything else ("Chicken teriyaki sauce", "salt and pepper",
//! "gochujang") is unknown.
//!
//! Grams ([`grams`]): g, oz and lb directly; cup, tbsp, tsp, ml and fl oz through the food's own cup weight (US
//! cup = 236.588 ml); a pinch is 1/16 tsp; count through the food's "each" portion, clove through its clove
//! portion, can through its can weight. A unit the food has no weight for leaves the ingredient unresolved.
//! `to_taste` lines have no amount and add nothing, except salt (ticket #125): a salt line with no amount ("Salt",
//! "Kosher salt & pepper", to taste) counts [`SALT_TO_TASTE_TSP`] of table salt per serving, once per recipe,
//! so its sodium isn't zero ([`salt_to_taste`]; the Recipe's `saltAssumed` says so).
//!
//! Per serving ([`derive`]): the sum over the ingredients ÷ servings, per nutrient. A nutrient is HelloFork's
//! when every ingredient with an amount is known, has a gram weight for its unit, and has a USDA value for that
//! nutrient; otherwise it is the Agent's figure for that nutrient, marked [`NutrientSource::Agent`]. The
//! Agent's own figures are kept in `agentNutrition` the first time the core sees a recipe, so recomputing (on
//! every read, and at each serving size) always falls back to them, never to an earlier result.

pub mod build;
pub mod names;

use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

use crate::allergens::words;
use crate::types::{Ingredient, NutrientSource, Nutrition, NutritionSources, RecipeDraft, Unit};

/// The bundled table, as `hellofork-dev usda-table` writes it.
pub const TABLE_TSV: &str = include_str!("../../data/usda-nutrition.tsv");

/// One US cup in millilitres.
const CUP_ML: f64 = 236.588_236_5;
const OZ_G: f64 = 28.349_523_125;
const LB_G: f64 = 453.592_37;
const FL_OZ_ML: f64 = CUP_ML / 8.0;

/// Table salt assumed per serving for a salt line with no amount ("salt, to taste"), in teaspoons (ticket #125).
///
/// A quarter teaspoon is about 580 mg of sodium with the bundled USDA row for table salt (FDC 173468: 38,758 mg
/// per 100 g, 6 g per tsp), in line with the FDA's figure of about 2,300 mg sodium in a teaspoon of salt (FDA, "Sodium in
/// Your Diet", fda.gov/food/nutrition-education-resources-materials/sodium-your-diet). It is HelloFork's own
/// default, a light seasoning: a quarter of a teaspoon per serving is a fourth of the 2,300 mg a day the NASEM
/// Chronic Disease Risk Reduction intake allows (see `crate::goals`), so on its own it stays under the Lower
/// sodium line (766 mg) and a dish already salty from its other ingredients goes over it.
pub const SALT_TO_TASTE_TSP: f64 = 0.25;

/// USDA's "Salt, table" row, what [`names::NAMES`] maps "salt" to.
const SALT_FDC_ID: u32 = 173468;

/// One table row: a USDA food's nutrients per 100 g (in `Nutrition`'s order: energy, fat, saturated fat,
/// carbohydrate, sugar, fibre, protein, cholesterol, sodium; `None` where USDA gives no value) and its gram weights.
#[derive(Debug, Clone, PartialEq)]
pub struct Food {
    pub fdc_id: u32,
    pub description: String,
    pub per_100g: [Option<f64>; 9],
    pub cup_g: Option<f64>,
    pub tbsp_g: Option<f64>,
    pub tsp_g: Option<f64>,
    pub each_g: Option<f64>,
    pub clove_g: Option<f64>,
    pub can_g: Option<f64>,
}

fn opt(s: &str) -> Option<f64> {
    if s.is_empty() {
        None
    } else {
        Some(s.parse().expect("usda-nutrition.tsv holds numbers"))
    }
}

static FOODS: LazyLock<HashMap<u32, Food>> = LazyLock::new(|| {
    TABLE_TSV
        .lines()
        .skip(1)
        .filter(|l| !l.is_empty())
        .map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            let fdc_id: u32 = f[0].parse().expect("usda-nutrition.tsv: fdc_id");
            let mut per_100g = [None; 9];
            for (i, v) in per_100g.iter_mut().enumerate() {
                *v = opt(f[3 + i]);
            }
            let food = Food {
                fdc_id,
                description: f[2].to_string(),
                per_100g,
                cup_g: opt(f[12]),
                tbsp_g: opt(f[13]),
                tsp_g: opt(f[14]),
                each_g: opt(f[15]),
                clove_g: opt(f[16]),
                can_g: opt(f[17]),
            };
            (fdc_id, food)
        })
        .collect()
});

static PHRASES: LazyLock<Vec<(Vec<String>, u32)>> = LazyLock::new(|| {
    names::NAMES
        .iter()
        .map(|(phrase, id)| (words(phrase), *id))
        .collect()
});

static NEUTRAL_WORDS: LazyLock<BTreeSet<String>> =
    LazyLock::new(|| names::NEUTRAL.iter().flat_map(|w| words(w)).collect());

/// Every food in the bundled table, by fdc_id.
pub fn foods() -> &'static HashMap<u32, Food> {
    &FOODS
}

/// The table's food for an ingredient name, or `None` when the name isn't fully known (see the module doc).
pub fn food_for(name: &str) -> Option<&'static Food> {
    let tokens = words(name);
    let mut found = None;
    let mut i = 0;
    while i < tokens.len() {
        let best = PHRASES
            .iter()
            .filter(|(p, _)| !p.is_empty() && tokens[i..].starts_with(p))
            .max_by_key(|(p, _)| p.len());
        match best {
            Some((p, id)) => {
                if found.is_some_and(|f| f != *id) {
                    return None;
                }
                found = Some(*id);
                i += p.len();
            }
            None => {
                let t = &tokens[i];
                if !NEUTRAL_WORDS.contains(t) && !t.chars().all(|c| c.is_ascii_digit()) {
                    return None;
                }
                i += 1;
            }
        }
    }
    found.and_then(|id| FOODS.get(&id))
}

/// An amount of a food in grams, or `None` when the food has no weight for the unit.
pub fn grams(food: &Food, amount: f64, unit: Unit) -> Option<f64> {
    let per_ml = || food.cup_g.map(|c| c / CUP_ML);
    Some(match unit {
        Unit::G => amount,
        Unit::Oz => amount * OZ_G,
        Unit::Lb => amount * LB_G,
        Unit::Cup => amount * food.cup_g?,
        Unit::Tbsp => amount * food.tbsp_g?,
        Unit::Tsp => amount * food.tsp_g?,
        Unit::Pinch => amount * food.tsp_g? / 16.0,
        Unit::Ml => amount * per_ml()?,
        Unit::FlOz => amount * FL_OZ_ML * per_ml()?,
        Unit::Count => amount * food.each_g?,
        Unit::Clove => amount * food.clove_g?,
        Unit::Can => amount * food.can_g?,
        Unit::ToTaste => return None,
    })
}

/// Whether `ing` is salt with no amount: a `to_taste` line, or one without an amount, whose name has the word
/// "salt" ("Salt", "Kosher salt, to taste", "Salt & pepper", "Garlic salt"), and isn't a salt substitute ("Salt-free
/// seasoning", "No-salt seasoning", "Salt substitute"). "Salted butter" is another word. A measured salt line counts
/// its own amount on top: the default stands for the salting "to taste" adds.
fn is_unmeasured_salt(ing: &Ingredient) -> bool {
    if ing.unit != Unit::ToTaste && ing.amount.is_some() {
        return false;
    }
    let tokens = words(&ing.name);
    tokens.iter().any(|w| w == "salt")
        && !tokens
            .iter()
            .any(|w| w == "free" || w == "substitute" || w == "no")
}

/// Whether the recipe has a salt line with no amount, which [`per_serving`] counts as [`SALT_TO_TASTE_TSP`] of
/// salt per serving.
pub fn salt_to_taste(ingredients: &[Ingredient]) -> bool {
    ingredients.iter().any(is_unmeasured_salt)
}

/// Per-serving nutrients worked out from `ingredients` for `servings`, in `Nutrition`'s order; `None` for a
/// nutrient some ingredient can't give (unknown name, no gram weight for its unit, or no USDA value). Salt to taste
/// adds [`SALT_TO_TASTE_TSP`] of table salt per serving.
pub fn per_serving(ingredients: &[Ingredient], servings: u8) -> [Option<f64>; 9] {
    let mut total = [Some(0.0); 9];
    if servings == 0 {
        return [None; 9];
    }
    if salt_to_taste(ingredients) {
        let salt = &FOODS[&SALT_FDC_ID];
        let tsp = SALT_TO_TASTE_TSP * f64::from(servings);
        let g = grams(salt, tsp, Unit::Tsp).expect("the salt row has a teaspoon weight");
        for (t, v) in total.iter_mut().zip(salt.per_100g) {
            *t = t.and_then(|t| v.map(|v| t + v * g / 100.0));
        }
    }
    for ing in ingredients {
        let amount = match (ing.unit, ing.amount) {
            (Unit::ToTaste, _) | (_, None) => continue,
            (_, Some(a)) => a,
        };
        let g = food_for(&ing.name).and_then(|f| grams(f, amount, ing.unit).map(|g| (f, g)));
        for (i, t) in total.iter_mut().enumerate() {
            *t = match (*t, g) {
                (Some(t), Some((food, g))) => food.per_100g[i].map(|v| t + v * g / 100.0),
                _ => None,
            };
        }
    }
    total.map(|t| t.map(|t| t / f64::from(servings)))
}

fn get(n: &Nutrition) -> [f64; 9] {
    [
        n.energy_kcal,
        n.fat_g,
        n.saturated_fat_g,
        n.carbohydrate_g,
        n.sugar_g,
        n.dietary_fiber_g,
        n.protein_g,
        n.cholesterol_mg,
        n.sodium_mg,
    ]
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// Decides a draft's `nutrition` and `nutritionSources` from its ingredients at `base_servings` (see the module
/// doc), keeping the Agent's own figures in `agentNutrition` the first time.
pub fn derive(draft: &mut RecipeDraft) {
    derive_at(draft, draft.base_servings);
}

/// [`derive`] for ingredients already scaled to `servings` (the recipe page's people switch).
pub fn derive_at(draft: &mut RecipeDraft, servings: u8) {
    let agent = get(draft
        .agent_nutrition
        .get_or_insert_with(|| draft.nutrition.clone()));
    let computed = per_serving(&draft.ingredients, servings);
    let pick = |i: usize| match computed[i] {
        Some(v) => (round1(v), NutrientSource::HelloFork),
        None => (agent[i], NutrientSource::Agent),
    };
    let p: [(f64, NutrientSource); 9] = std::array::from_fn(pick);
    draft.nutrition = Nutrition {
        energy_kcal: p[0].0,
        fat_g: p[1].0,
        saturated_fat_g: p[2].0,
        carbohydrate_g: p[3].0,
        sugar_g: p[4].0,
        dietary_fiber_g: p[5].0,
        protein_g: p[6].0,
        cholesterol_mg: p[7].0,
        sodium_mg: p[8].0,
    };
    draft.salt_assumed = p[8].1 == NutrientSource::HelloFork && salt_to_taste(&draft.ingredients);
    draft.nutrition_sources = NutritionSources {
        energy_kcal: p[0].1,
        fat_g: p[1].1,
        saturated_fat_g: p[2].1,
        carbohydrate_g: p[3].1,
        sugar_g: p[4].1,
        dietary_fiber_g: p[5].1,
        protein_g: p[6].1,
        cholesterol_mg: p[7].1,
        sodium_mg: p[8].1,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_points_at_a_table_row() {
        for (phrase, id) in names::NAMES {
            assert!(FOODS.contains_key(id), "{phrase}: {id} is not in the table");
        }
    }

    #[test]
    fn no_phrase_is_listed_twice() {
        let mut seen = BTreeSet::new();
        for (phrase, _) in names::NAMES {
            assert!(seen.insert(words(phrase)), "{phrase} is listed twice");
        }
    }

    #[test]
    fn every_phrase_finds_its_food() {
        for (phrase, id) in names::NAMES {
            assert_eq!(food_for(phrase).map(|f| f.fdc_id), Some(*id), "{phrase}");
        }
    }
}
