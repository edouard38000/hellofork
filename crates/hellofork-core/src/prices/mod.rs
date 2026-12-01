//! Price estimates (ticket #107): what a serving, a Box and a Plan's week probably cost, from public US average
//! retail prices bundled with the app. Never from Instacart: its search prices are hidden from the Agent and its
//! developer platform returns none (spec #103). Every figure is a Price estimate, and the screens say so.
//!
//! The table (`data/us-prices.tsv`, `data/PRICES.md` says where each number comes from): BLS Average Price Data,
//! U.S. city average, averaged over the last 12 published months, and USDA ERS Fruit and Vegetable Prices (2023).
//! Both are public domain. [`foods::FOODS`] says which row prices each food of the nutrition table and the
//! package a store sells it in.
//!
//! Matching: an ingredient name finds its food the way the nutrition table does ([`crate::nutrition::food_for`]);
//! a name the table doesn't know falls back to its category by its last word ([`foods::CATEGORIES`]).
//!
//! The formula is Grocy's (MIT, `grocy/grocy`, "price per stock unit"): cost = amount used × price per unit, the
//! amount converted to the price's unit first. Here every price is per gram (the row's price ÷ the grams it
//! buys), and amounts become grams through the nutrition table's weights ([`crate::nutrition::grams`]); a `can`
//! of a canned food is its package's net weight.
//!
//! - A Recipe ([`recipe_estimate`]): the prorated cost of its non-Pantry ingredients ÷ its servings. An
//!   ingredient with no amount (to taste) adds nothing. One that can't be priced (unknown, no public price, no
//!   weight for its unit) makes it partial; none priced at all gives no estimate. A partial figure leaves out what it
//!   can't price, often the main protein, so the Save money goal ranks it after every full one.
//! - A Box line ([`line_cost`]): whole packages, as the person buys them (a line with no amount is one package),
//!   so a Box's per-serving figure runs above its recipes' prorated ones. The Box total ([`box_estimate`]) adds
//!   up its non-Pantry lines, so a Pantry item counts only once the person moves it to the Order.
//! - A Plan's week ([`plan_estimate`]): the typical per-serving estimate of the demo recipes × people × recipes.

pub mod foods;

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::allergens::words;
use crate::nutrition::{Food, food_for, foods as nutrition_foods, grams};
use crate::shopping::is_staple;
use crate::types::{BoxLine, Ingredient, PriceEstimate, RecipeDraft, Unit, WeekPriceEstimate};

/// The bundled price table.
pub const TABLE_TSV: &str = include_str!("../../data/us-prices.tsv");

/// The package a store sells a food in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pack {
    /// One pound.
    Lb,
    /// One item: the food's "each" portion in the nutrition table (a pound when it has none).
    Each,
    /// A fixed weight in grams.
    Grams(f64),
    /// A can of this net weight in grams; a `can` amount counts these.
    Can(f64),
}

/// One price row: `usd` buys `grams` of the item.
#[derive(Debug, Clone, PartialEq)]
pub struct Price {
    pub source: String,
    pub usd: f64,
    pub grams: f64,
    pub item: String,
}

impl Price {
    pub fn per_gram(&self) -> f64 {
        self.usd / self.grams
    }
}

static PRICES: LazyLock<HashMap<String, Price>> = LazyLock::new(|| {
    TABLE_TSV
        .lines()
        .skip(1)
        .filter(|l| !l.is_empty())
        .map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            let price = Price {
                source: f[0].to_string(),
                usd: f[1].parse().expect("us-prices.tsv: usd"),
                grams: f[2].parse().expect("us-prices.tsv: grams"),
                item: f[5].to_string(),
            };
            (price.source.clone(), price)
        })
        .collect()
});

static BY_FOOD: LazyLock<HashMap<u32, (&'static str, Pack)>> = LazyLock::new(|| {
    foods::FOODS
        .iter()
        .map(|(id, source, pack)| (*id, (*source, *pack)))
        .collect()
});

/// Every row of the bundled price table, by source ("bls:FF1101").
pub fn prices() -> &'static HashMap<String, Price> {
    &PRICES
}

/// A food with its price and package.
#[derive(Debug, Clone, Copy)]
pub struct Priced {
    pub food: &'static Food,
    pub price: &'static Price,
    pub pack: Pack,
}

impl Priced {
    /// One package's weight in grams.
    pub fn pack_grams(&self) -> f64 {
        match self.pack {
            Pack::Lb => foods::LB,
            Pack::Each => self.food.each_g.unwrap_or(foods::LB),
            Pack::Grams(g) | Pack::Can(g) => g,
        }
    }

    /// An amount in grams for pricing: a can of a canned food is its package; anything else goes through the
    /// nutrition table's weights. `None` when the food has no weight for the unit.
    pub fn grams(&self, amount: f64, unit: Unit) -> Option<f64> {
        match (unit, self.pack) {
            (Unit::Can, Pack::Can(g)) => Some(amount * g),
            _ => grams(self.food, amount, unit),
        }
    }
}

/// The food an ingredient name is priced as, with its price: the nutrition table's food for the name, else its
/// category's ([`foods::CATEGORIES`]); `None` when neither has a public price.
pub fn priced(name: &str) -> Option<Priced> {
    let food = food_for(name).or_else(|| {
        let last = words(name).pop()?;
        let (_, id) = foods::CATEGORIES.iter().find(|(w, _)| *w == last)?;
        nutrition_foods().get(id)
    })?;
    let (source, pack) = BY_FOOD.get(&food.fdc_id)?;
    Some(Priced {
        food,
        price: PRICES.get(*source)?,
        pack: *pack,
    })
}

/// What `amount` `unit` of `name` costs, prorated (Grocy's formula), or `None` when it can't be priced.
pub fn cost(name: &str, amount: f64, unit: Unit) -> Option<f64> {
    let p = priced(name)?;
    Some(p.grams(amount, unit)? * p.price.per_gram())
}

/// What a Box line costs in whole packages, or `None` when it can't be priced. A line with no amount (to taste)
/// is one package.
pub fn line_cost(name: &str, amount: Option<f64>, unit: Unit) -> Option<f64> {
    let p = priced(name)?;
    let pack = p.pack_grams();
    let packs = match amount.filter(|a| *a > 0.0 && unit != Unit::ToTaste) {
        Some(a) => (p.grams(a, unit)? / pack - 1e-9).ceil().max(1.0),
        None => 1.0,
    };
    Some(packs * pack * p.price.per_gram())
}

/// To the cent.
pub fn cents(usd: f64) -> f64 {
    (usd * 100.0).round() / 100.0
}

/// Whether an ingredient is a Pantry item for a Recipe's estimate: flagged by the Agent or a built-in Staple.
fn pantry(ing: &Ingredient) -> bool {
    ing.pantry || is_staple(&ing.name, &[])
}

/// A Recipe's per-serving Price estimate from `ingredients` for `servings` (see the module doc), or `None` when
/// none of its non-Pantry ingredients can be priced.
pub fn estimate(ingredients: &[Ingredient], servings: u8) -> Option<PriceEstimate> {
    if servings == 0 {
        return None;
    }
    let (mut total, mut priced_any, mut partial) = (0.0, false, false);
    for ing in ingredients.iter().filter(|i| !pantry(i)) {
        let Some(amount) = ing.amount.filter(|a| *a > 0.0 && ing.unit != Unit::ToTaste) else {
            continue;
        };
        match cost(&ing.name, amount, ing.unit) {
            Some(c) => {
                total += c;
                priced_any = true;
            }
            None => partial = true,
        }
    }
    priced_any.then(|| PriceEstimate {
        per_serving_usd: cents(total / f64::from(servings)),
        partial,
    })
}

/// [`estimate`] for a Recipe at its `baseServings`.
pub fn recipe_estimate(draft: &RecipeDraft) -> Option<PriceEstimate> {
    estimate(&draft.ingredients, draft.base_servings)
}

/// The Box's Price estimate from its lines' `price_usd`: the non-Pantry lines' total, per serving for `people`
/// × `recipes`. `None` when no non-Pantry line can be priced or there are no recipes.
pub fn box_estimate(lines: &[BoxLine], people: u8, recipes: usize) -> Option<WeekPriceEstimate> {
    let order: Vec<&BoxLine> = lines.iter().filter(|l| !l.pantry).collect();
    let total: f64 = order.iter().filter_map(|l| l.price_usd).sum();
    let servings = f64::from(people) * recipes as f64;
    (order.iter().any(|l| l.price_usd.is_some()) && servings > 0.0).then(|| WeekPriceEstimate {
        total_usd: cents(total),
        per_serving_usd: cents(total / servings),
        partial: order.iter().any(|l| l.price_usd.is_none()),
    })
}

/// A Plan's typical week: the mean per-serving estimate of the demo recipes HelloFork can price in full (all of
/// them, marked partial, if none can) × `people` × `recipes_per_week`.
pub fn plan_estimate(people: u8, recipes_per_week: u8) -> Option<WeekPriceEstimate> {
    let all: Vec<PriceEstimate> = crate::agent::demo::recipes()
        .iter()
        .filter_map(recipe_estimate)
        .collect();
    let full: Vec<f64> = all
        .iter()
        .filter(|e| !e.partial)
        .map(|e| e.per_serving_usd)
        .collect();
    let (figures, partial) = if full.is_empty() {
        (all.iter().map(|e| e.per_serving_usd).collect(), true)
    } else {
        (full, false)
    };
    if figures.is_empty() {
        return None;
    }
    let per_serving = cents(figures.iter().sum::<f64>() / figures.len() as f64);
    Some(WeekPriceEstimate {
        total_usd: cents(per_serving * f64::from(people) * f64::from(recipes_per_week)),
        per_serving_usd: per_serving,
        partial,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_food_names_a_price_row_and_a_table_food() {
        for (id, source, _) in foods::FOODS {
            assert!(PRICES.contains_key(*source), "{id}: no price row {source}");
            assert!(
                nutrition_foods().contains_key(id),
                "{id} is not in the nutrition table"
            );
        }
    }

    #[test]
    fn no_food_is_listed_twice() {
        let mut seen = BTreeSet::new();
        for (id, _, _) in foods::FOODS {
            assert!(seen.insert(*id), "{id} is listed twice");
        }
    }

    #[test]
    fn every_category_food_is_priced() {
        for (word, id) in foods::CATEGORIES {
            assert!(BY_FOOD.contains_key(id), "{word}: {id} has no price");
        }
    }

    #[test]
    fn every_price_row_is_used() {
        let used: BTreeSet<&str> = foods::FOODS.iter().map(|(_, s, _)| *s).collect();
        for source in PRICES.keys() {
            assert!(used.contains(source.as_str()), "{source} prices nothing");
        }
    }
}
