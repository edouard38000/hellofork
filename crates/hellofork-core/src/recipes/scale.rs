//! Scaling a Recipe for the recipe page's people switch (2, 3, 4, 6), in US units with kitchen rounding.
//!
//! Lifted from the earlier recipe-video project's `scaler` crate (`scale` / `scale_quantity`: factor = people / servings, always from
//! the base amounts, pinch and "to taste" untouched, pieces kept whole-ish, float noise ignored) and extended
//! for US kitchens instead of converting to metric.
//!
//! **The unit ladder** ([`kitchen_amount`]) is the one rule for which unit an amount is shown in: the recipe
//! page, the step text ([`super::steps`]) and the Box ([`crate::shopping::build_box`]) all go through it, so the
//! same quantity always reads the same. The unit depends only on how much there is, so as servings go up a unit
//! only ever moves up the ladder, never back down:
//!
//! - volume (tsp, tbsp, cup, fl oz): under 1 tbsp in tsp (kitchen fractions ¼ ⅓ ½ ⅔ ¾, at least ¼); from
//!   1 tbsp to under ¼ cup in tbsp, to the quarter (no thirds of a tablespoon); from ¼ cup in cups, kitchen
//!   fractions. Each step is taken on the amount already rounded in the smaller unit, so "3 tsp" or "4 tbsp"
//!   never shows: they read "1 tbsp" and "¼ cup";
//! - weight (oz, lb): under 1 lb in oz (to the quarter under 1 oz, else to the half, so a stated 4½ oz pack
//!   reads 4½ oz); from 1 lb in pounds, to the quarter;
//! - counts and cans to the nearest half, never below ½; garlic cloves to the whole clove;
//! - grams and millilitres to the whole, to 5 from 100 (metric stays metric);
//! - pinches and "to taste" stay as written.
//!
//! The front end's `src/lib/scale.ts` mirrors these rules for the test fakes; the core is the source of truth. The
//! shared cases in `src/data/fixtures/scaling-cases.json` run against both (`tests/it/scaling_cases.rs` and
//! `src/lib/lib.test.ts`), so the two can't drift apart unnoticed.

use crate::types::{Ingredient, Recipe, ScaledRecipe, Unit};

/// The people counts the recipe page offers (the Plan's choices).
pub const PEOPLE: [u8; 4] = [2, 3, 4, 6];

/// The Recipe with its amounts for `people`, from its base amounts: the ingredient list and any amount written in
/// the steps' text ([`super::steps`]), in kitchen fractions.
pub fn scale_recipe(recipe: &Recipe, people: u8) -> ScaledRecipe {
    let base = if recipe.draft.base_servings == 0 {
        people
    } else {
        recipe.draft.base_servings
    };
    let factor = f64::from(people) / f64::from(base);
    let mut scaled = recipe.clone();
    scaled.draft.ingredients = recipe
        .draft
        .ingredients
        .iter()
        .map(|i| scale_ingredient(i, factor))
        .collect();
    for step in &mut scaled.draft.steps {
        step.text = super::steps::scale_step_text(&step.text, factor);
    }
    // Per serving from the amounts as shown for `people` (kitchen-rounded), not the base amounts.
    crate::nutrition::derive_at(&mut scaled.draft, people);
    ScaledRecipe {
        recipe: scaled,
        people,
        factor,
    }
}

pub fn scale_ingredient(ing: &Ingredient, factor: f64) -> Ingredient {
    let mut out = ing.clone();
    if let Some(amount) = ing.amount {
        let (amount, unit) = scale_amount(amount, ing.unit, factor);
        out.amount = Some(amount);
        out.unit = unit;
    }
    out
}

/// One amount times `factor`, read through the unit ladder ([`kitchen_amount`]). Pinches and "to taste" stay.
pub fn scale_amount(amount: f64, unit: Unit, factor: f64) -> (f64, Unit) {
    match unit {
        Unit::Pinch | Unit::ToTaste => (amount, unit),
        _ => kitchen_amount(amount * factor, unit),
    }
}

/// Teaspoons in one of a volume unit.
fn tsp_in(unit: Unit) -> Option<f64> {
    Some(match unit {
        Unit::Tsp => 1.0,
        Unit::Tbsp => 3.0,
        Unit::FlOz => 6.0,
        Unit::Cup => 48.0,
        _ => return None,
    })
}

/// Ounces in one of a weight unit.
fn oz_in(unit: Unit) -> Option<f64> {
    Some(match unit {
        Unit::Oz => 1.0,
        Unit::Lb => 16.0,
        _ => return None,
    })
}

/// The unit ladder: an amount of `unit`, rounded and named the way a US kitchen reads it (see the module docs).
/// Pinches and "to taste" are returned as given.
pub fn kitchen_amount(v: f64, unit: Unit) -> (f64, Unit) {
    // Float noise from unit conversions (grams back to ounces) must not tip a rounding either way.
    let v = (v * 1e6).round() / 1e6;
    if let Some(per) = tsp_in(unit) {
        return volume(v * per);
    }
    if let Some(per) = oz_in(unit) {
        return weight(v * per);
    }
    match unit {
        Unit::Pinch | Unit::ToTaste => (v, unit),
        Unit::Count | Unit::Can => (round_to(v, 2.0).max(0.5), unit),
        Unit::Clove => (v.round().max(1.0), unit),
        // Volume and weight units returned above.
        Unit::Tsp | Unit::Tbsp | Unit::Cup | Unit::FlOz | Unit::Oz | Unit::Lb => (v, unit),
        Unit::G | Unit::Ml => (
            if v >= 100.0 {
                (v / 5.0).round() * 5.0
            } else {
                v.round().max(1.0)
            },
            unit,
        ),
    }
}

/// tsp → tbsp → cup, each step taken on the amount rounded in the smaller unit.
fn volume(tsp: f64) -> (f64, Unit) {
    let in_tsp = kitchen(tsp);
    if in_tsp < 3.0 {
        return (in_tsp, Unit::Tsp);
    }
    let in_tbsp = round_to(tsp / 3.0, 4.0);
    if in_tbsp < 4.0 {
        return (in_tbsp, Unit::Tbsp);
    }
    (kitchen(tsp / 48.0), Unit::Cup)
}

/// oz → lb at one pound.
fn weight(oz: f64) -> (f64, Unit) {
    let in_oz = if oz < 1.0 {
        round_to(oz, 4.0).max(0.25)
    } else {
        round_to(oz, 2.0)
    };
    if in_oz < 16.0 {
        return (in_oz, Unit::Oz);
    }
    (round_to(oz / 16.0, 4.0), Unit::Lb)
}

/// Kitchen fractions of one unit: what measuring cups and spoons hold.
const FRACTIONS: [f64; 7] = [0.0, 0.25, 1.0 / 3.0, 0.5, 2.0 / 3.0, 0.75, 1.0];

/// The nearest whole-plus-kitchen-fraction, at least ¼, with thirds kept to two decimals (1.33, 0.67). A tie
/// goes to the smaller.
fn kitchen(v: f64) -> f64 {
    let whole = v.floor();
    let frac = v - whole;
    let best = FRACTIONS
        .iter()
        .copied()
        .min_by(|a, b| (a - frac).abs().total_cmp(&(b - frac).abs()))
        .unwrap_or(0.0);
    round2(whole + best).max(0.25)
}

/// Rounds to the nearest 1/`steps`.
fn round_to(v: f64, steps: f64) -> f64 {
    (v * steps).round() / steps
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(amount: f64, unit: Unit, factor: f64) -> (f64, Unit) {
        scale_amount(amount, unit, factor)
    }

    #[test]
    fn spoons_climb_tsp_tbsp_cup_by_how_much_there_is() {
        assert_eq!(s(1.0, Unit::Tsp, 3.0), (1.0, Unit::Tbsp));
        assert_eq!(s(1.5, Unit::Tsp, 3.0), (1.5, Unit::Tbsp));
        assert_eq!(s(1.0, Unit::Tsp, 1.5), (1.5, Unit::Tsp));
        assert_eq!(s(1.0, Unit::Tsp, 2.5), (2.5, Unit::Tsp));
        // 4 tsp is past 1 tbsp: tablespoons, to the quarter.
        assert_eq!(s(2.0, Unit::Tsp, 2.0), (1.25, Unit::Tbsp));
        // Under 1 tbsp reads in teaspoons, wherever it came from.
        assert_eq!(s(1.0, Unit::Tbsp, 0.5), (1.5, Unit::Tsp));
        // 2.9 tsp rounds to 3 tsp, so it reads 1 tbsp, never "3 tsp".
        assert_eq!(s(2.9, Unit::Tsp, 1.0), (1.0, Unit::Tbsp));
        // 6 tbsp is ⅜ cup: the nearest kitchen fraction is ⅓.
        assert_eq!(s(2.0, Unit::Tbsp, 3.0), (0.33, Unit::Cup));
        assert_eq!(s(2.0, Unit::Tbsp, 2.0), (0.25, Unit::Cup));
        assert_eq!(s(4.0, Unit::Tbsp, 2.0), (0.5, Unit::Cup));
        assert_eq!(s(2.0, Unit::Tsp, 8.0), (0.33, Unit::Cup));
        assert_eq!(s(2.75, Unit::Tbsp, 1.5), (0.25, Unit::Cup));
        assert_eq!(s(3.75, Unit::Tbsp, 1.0), (3.75, Unit::Tbsp));
        assert_eq!(s(4.0, Unit::FlOz, 2.0), (1.0, Unit::Cup));
        assert_eq!(s(1.0, Unit::FlOz, 1.0), (2.0, Unit::Tbsp));
    }

    #[test]
    fn no_thirds_of_a_tablespoon() {
        // The Box's "7⅓ tbsp" of oil: 4 tbsp or more reads in cups, on the nearest kitchen fraction.
        assert_eq!(kitchen_amount(22.0 / 3.0, Unit::Tbsp), (0.5, Unit::Cup));
        for sixths in 18..72 {
            let (amount, unit) = kitchen_amount(f64::from(sixths) / 6.0, Unit::Tsp);
            if unit == Unit::Tbsp {
                assert_eq!(
                    (amount * 4.0).fract(),
                    0.0,
                    "{sixths}/6 tsp -> {amount} tbsp"
                );
                assert!(amount < 4.0);
            }
        }
    }

    #[test]
    fn cups_take_thirds_and_quarters() {
        // 1⅛ cups: a tie between 1 and 1¼ goes to the smaller.
        assert_eq!(s(0.75, Unit::Cup, 1.5), (1.0, Unit::Cup));
        assert_eq!(s(0.75, Unit::Cup, 2.0), (1.5, Unit::Cup));
        assert_eq!(s(0.5, Unit::Cup, 1.5), (0.75, Unit::Cup));
        assert_eq!(s(0.33, Unit::Cup, 2.0), (0.67, Unit::Cup));
        // A tenth of a cup is under ¼ cup: tablespoons.
        assert_eq!(s(0.1, Unit::Cup, 1.0), (1.5, Unit::Tbsp));
    }

    #[test]
    fn ounces_become_pounds_at_one_pound() {
        assert_eq!(s(12.0, Unit::Oz, 2.0), (1.5, Unit::Lb));
        // 18 oz is past 1 lb: pounds, to the quarter (a tie goes up).
        assert_eq!(s(12.0, Unit::Oz, 1.5), (1.25, Unit::Lb));
        assert_eq!(s(10.0, Unit::Oz, 2.0), (1.25, Unit::Lb));
        assert_eq!(s(8.0, Unit::Oz, 2.0), (1.0, Unit::Lb));
        assert_eq!(s(10.0, Unit::Oz, 1.5), (15.0, Unit::Oz));
        assert_eq!(s(1.5, Unit::Oz, 1.5), (2.5, Unit::Oz));
        assert_eq!(s(0.25, Unit::Oz, 1.0), (0.25, Unit::Oz));
        // A stated half ounce stays a half ounce under 1 lb, at any size.
        assert_eq!(s(4.5, Unit::Oz, 1.0), (4.5, Unit::Oz));
        assert_eq!(s(9.5, Unit::Oz, 1.0), (9.5, Unit::Oz));
        assert_eq!(s(4.5, Unit::Oz, 2.0), (9.0, Unit::Oz));
        assert_eq!(s(9.5, Unit::Oz, 1.5), (14.5, Unit::Oz));
        assert_eq!(s(5.0, Unit::Oz, 1.5), (7.5, Unit::Oz));
        // Under a pound reads in ounces, wherever it came from.
        assert_eq!(s(1.0, Unit::Lb, 0.5), (8.0, Unit::Oz));
        assert_eq!(s(1.0, Unit::Lb, 1.5), (1.5, Unit::Lb));
    }

    #[test]
    fn pieces_round_to_the_half_and_pinches_stay() {
        assert_eq!(s(1.0, Unit::Count, 1.5), (1.5, Unit::Count));
        assert_eq!(s(3.0, Unit::Clove, 1.5), (5.0, Unit::Clove));
        assert_eq!(s(1.0, Unit::Count, 0.5), (0.5, Unit::Count));
        assert_eq!(s(1.0, Unit::Can, 3.0), (3.0, Unit::Can));
        assert_eq!(s(2.0, Unit::Count, 1.0000000001), (2.0, Unit::Count));
        assert_eq!(s(1.0, Unit::Pinch, 3.0), (1.0, Unit::Pinch));
        assert_eq!(s(250.0, Unit::G, 1.5), (375.0, Unit::G));
        assert_eq!(s(30.0, Unit::Ml, 1.5), (45.0, Unit::Ml));
    }

    /// Position on the ladder: a unit further up is a bigger number.
    fn rung(unit: Unit) -> u8 {
        match unit {
            Unit::Tsp | Unit::Oz => 0,
            Unit::Tbsp | Unit::Lb => 1,
            Unit::Cup => 2,
            _ => 0,
        }
    }

    fn in_small(amount: f64, unit: Unit) -> f64 {
        amount * tsp_in(unit).or_else(|| oz_in(unit)).unwrap_or(1.0)
    }

    #[test]
    fn units_never_go_back_down_as_servings_go_up() {
        let units = [
            Unit::Tsp,
            Unit::Tbsp,
            Unit::Cup,
            Unit::FlOz,
            Unit::Oz,
            Unit::Lb,
        ];
        for unit in units {
            for base in [1u8, 2, 4] {
                for quarters in 1..=160 {
                    let amount = f64::from(quarters) / 4.0;
                    let mut last: Option<(f64, Unit)> = None;
                    for people in PEOPLE {
                        let factor = f64::from(people) / f64::from(base);
                        let (a, u) = s(amount, unit, factor);
                        if let Some((la, lu)) = last {
                            assert!(
                                rung(u) >= rung(lu),
                                "{amount} {unit:?} for {base}: {la} {lu:?} then {a} {u:?} at {people}"
                            );
                            assert!(
                                in_small(a, u) >= in_small(la, lu) - 1e-9,
                                "{amount} {unit:?} for {base}: {la} {lu:?} then {a} {u:?} at {people}"
                            );
                        }
                        last = Some((a, u));
                    }
                }
            }
        }
    }

    #[test]
    fn the_ladder_is_the_same_whatever_unit_an_amount_comes_in() {
        // 20 oz and 1¼ lb are one amount: they read the same.
        assert_eq!(
            kitchen_amount(20.0, Unit::Oz),
            kitchen_amount(1.25, Unit::Lb)
        );
        assert_eq!(
            kitchen_amount(6.0, Unit::Tbsp),
            kitchen_amount(18.0, Unit::Tsp)
        );
        assert_eq!(
            kitchen_amount(4.0, Unit::FlOz),
            kitchen_amount(0.5, Unit::Cup)
        );
        // Float noise from a round trip through grams does not move a rounding: 15¾ oz rounds up to 1 lb.
        assert_eq!(
            kitchen_amount(15.75 * 0.999_999_999_9, Unit::Oz),
            (1.0, Unit::Lb)
        );
    }
}
