//! Scaling a Recipe for the recipe page's people switch (2, 3, 4, 6), in US units with kitchen rounding.
//!
//! Lifted from the earlier recipe-video project's `scaler` crate (`scale` / `scale_quantity`: factor = people / servings, always from
//! the base amounts, pinch and "to taste" untouched, pieces kept whole-ish, float noise ignored) and extended
//! for US kitchens instead of converting to metric:
//!
//! - spoons and cups round to kitchen fractions (¼, ⅓, ½, ⅔, ¾), never below ¼;
//! - a spoon or ounce amount moves up a unit only when it lands exactly on a kitchen fraction of the bigger one
//!   (tsp to tbsp only on the quarter, so 4 tsp stays 4 tsp; 6 tsp → 2 tbsp, 16 tsp → ⅓ cup, 8 tbsp → ½ cup, 24 oz → 1½ lb, 16 fl oz → 2 cups), so nothing is rounded away;
//! - counts and cans round to the nearest half, never below ½; garlic cloves to the whole clove;
//! - ounces under 4 to the half, above to the whole; pounds to the quarter; grams and millilitres to the
//!   whole, to 5 from 100.
//!
//! The front end's `src/lib/scale.ts` mirrors these rules for the test fakes; the core is the source of truth.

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

/// One amount times `factor`, rounded the way a US kitchen reads it; the unit may move up (tsp → tbsp → cup,
/// oz → lb, fl oz → cup) when the amount lands on a kitchen fraction of the bigger unit.
pub fn scale_amount(amount: f64, unit: Unit, factor: f64) -> (f64, Unit) {
    let v = amount * factor;
    match unit {
        Unit::Pinch | Unit::ToTaste => (amount, unit),
        Unit::Count | Unit::Can => (round_to(v, 2.0).max(0.5), unit),
        Unit::Clove => (v.round().max(1.0), unit),
        Unit::Tsp => {
            if v >= 12.0
                && let Some(cups) = exact_kitchen(v, 48.0)
            {
                return (cups, Unit::Cup);
            }
            if v >= 3.0
                && let Some(tbsp) = exact_quarter(v / 3.0)
            {
                return (tbsp, Unit::Tbsp);
            }
            (kitchen(v), Unit::Tsp)
        }
        Unit::Tbsp => up_from_tbsp(v),
        Unit::Cup => (kitchen(v), Unit::Cup),
        Unit::FlOz => {
            if v >= 8.0
                && let Some(cups) = exact_kitchen(v, 8.0)
            {
                return (cups, Unit::Cup);
            }
            (round_to(v, 2.0), Unit::FlOz)
        }
        Unit::Oz => {
            if v >= 16.0
                && let Some(lb) = exact_quarter(v / 16.0)
            {
                return (lb, Unit::Lb);
            }
            (if v < 4.0 { round_to(v, 2.0) } else { v.round() }, Unit::Oz)
        }
        Unit::Lb => (round_to(v, 4.0).max(0.25), Unit::Lb),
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

fn up_from_tbsp(v: f64) -> (f64, Unit) {
    if v >= 4.0
        && let Some(cups) = exact_kitchen(v, 16.0)
    {
        return (cups, Unit::Cup);
    }
    (kitchen(v), Unit::Tbsp)
}

/// Kitchen fractions of one unit: what measuring cups and spoons hold.
const FRACTIONS: [f64; 7] = [0.0, 0.25, 1.0 / 3.0, 0.5, 2.0 / 3.0, 0.75, 1.0];

/// The nearest whole-plus-kitchen-fraction, at least ¼, with thirds kept to two decimals (1.33, 0.67).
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

/// `small` (an amount in a unit `per` times smaller) as a kitchen fraction of the bigger unit, when it lands on
/// one within a twentieth of the small unit: nothing measurable is rounded away.
fn exact_kitchen(small: f64, per: f64) -> Option<f64> {
    let v = small / per;
    let whole = v.floor();
    let frac = v - whole;
    let best = FRACTIONS
        .iter()
        .copied()
        .min_by(|a, b| (a - frac).abs().total_cmp(&(b - frac).abs()))
        .unwrap_or(0.0);
    let exact = whole + best;
    (exact > 0.0 && (exact - v).abs() * per < 0.05).then(|| round2(exact))
}

fn exact_quarter(v: f64) -> Option<f64> {
    let q = round_to(v, 4.0);
    ((q - v).abs() < 1e-6).then_some(q)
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
    fn spoons_move_up_only_on_a_kitchen_fraction() {
        assert_eq!(s(1.0, Unit::Tsp, 3.0), (1.0, Unit::Tbsp));
        assert_eq!(s(1.5, Unit::Tsp, 3.0), (1.5, Unit::Tbsp));
        assert_eq!(s(2.0, Unit::Tsp, 2.0), (4.0, Unit::Tsp));
        assert_eq!(s(1.5, Unit::Tsp, 3.0), (1.5, Unit::Tbsp));
        assert_eq!(s(1.0, Unit::Tsp, 1.5), (1.5, Unit::Tsp));
        assert_eq!(s(2.0, Unit::Tbsp, 2.0), (0.25, Unit::Cup));
        assert_eq!(s(2.0, Unit::Tbsp, 3.0), (6.0, Unit::Tbsp));
        assert_eq!(s(4.0, Unit::Tbsp, 2.0), (0.5, Unit::Cup));
        assert_eq!(s(2.0, Unit::Tsp, 8.0), (0.33, Unit::Cup));
        // Close to a fraction of the bigger unit is not enough.
        assert_eq!(s(12.4, Unit::Tsp, 1.0), (12.33, Unit::Tsp));
        assert_eq!(s(2.75, Unit::Tbsp, 1.5), (4.0, Unit::Tbsp));
    }

    #[test]
    fn cups_take_thirds_and_quarters() {
        // 1⅛ cups: a tie between 1 and 1¼ goes to the smaller.
        assert_eq!(s(0.75, Unit::Cup, 1.5), (1.0, Unit::Cup));
        assert_eq!(s(0.75, Unit::Cup, 2.0), (1.5, Unit::Cup));
        assert_eq!(s(0.5, Unit::Cup, 1.5), (0.75, Unit::Cup));
        assert_eq!(s(0.33, Unit::Cup, 2.0), (0.67, Unit::Cup));
        assert_eq!(s(0.1, Unit::Cup, 1.0), (0.25, Unit::Cup));
    }

    #[test]
    fn ounces_become_pounds_on_the_quarter() {
        assert_eq!(s(12.0, Unit::Oz, 2.0), (1.5, Unit::Lb));
        assert_eq!(s(12.0, Unit::Oz, 1.5), (18.0, Unit::Oz));
        assert_eq!(s(8.0, Unit::Oz, 2.0), (1.0, Unit::Lb));
        assert_eq!(s(1.5, Unit::Oz, 1.5), (2.5, Unit::Oz));
        assert_eq!(s(4.0, Unit::FlOz, 2.0), (1.0, Unit::Cup));
        assert_eq!(s(5.0, Unit::FlOz, 1.5), (7.5, Unit::FlOz));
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
}
