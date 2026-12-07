//! Generated amounts for the unit ladder (`hellofork_core::recipes::scale`): an amount in any
//! contract unit, drawn on the grids recipes write (quarters, thirds, whole grams) and anywhere
//! between, and the factors the people switch gives.

use ephyra::Source;
use hellofork_core::recipes::PEOPLE;
use hellofork_core::types::Unit;

pub const UNITS: [Unit; 13] = [
    Unit::G,
    Unit::Oz,
    Unit::Lb,
    Unit::Ml,
    Unit::FlOz,
    Unit::Cup,
    Unit::Tbsp,
    Unit::Tsp,
    Unit::Count,
    Unit::Clove,
    Unit::Can,
    Unit::Pinch,
    Unit::ToTaste,
];

/// What the ladder measures a unit in, and how many of that one unit holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Family {
    /// Teaspoons.
    Volume(f64),
    /// Ounces.
    Weight(f64),
    /// Its own unit: counts, cloves, cans, grams, millilitres, pinches.
    Own,
}

pub fn family(unit: Unit) -> Family {
    match unit {
        Unit::Tsp => Family::Volume(1.0),
        Unit::Tbsp => Family::Volume(3.0),
        Unit::FlOz => Family::Volume(6.0),
        Unit::Cup => Family::Volume(48.0),
        Unit::Oz => Family::Weight(1.0),
        Unit::Lb => Family::Weight(16.0),
        _ => Family::Own,
    }
}

/// Whether two units are measured the same way: both volumes, both weights, or the same unit.
pub fn same_dimension(a: Unit, b: Unit) -> bool {
    match (family(a), family(b)) {
        (Family::Volume(_), Family::Volume(_)) | (Family::Weight(_), Family::Weight(_)) => true,
        (Family::Own, Family::Own) => a == b,
        _ => false,
    }
}

/// An amount in its family's smallest unit (teaspoons, ounces, or the unit itself).
pub fn size(amount: f64, unit: Unit) -> f64 {
    match family(unit) {
        Family::Volume(per) | Family::Weight(per) => amount * per,
        Family::Own => amount,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Amount {
    pub value: f64,
    pub unit: Unit,
}

/// A positive amount: on a recipe's grid (quarters and thirds up to 40, whole numbers up to
/// 2000), or anywhere from a thousandth to 5000.
pub fn value(g: &mut Source) -> f64 {
    match g.int(0..=3u8) {
        0 => f64::from(g.int(1..=160u32)) / 4.0,
        1 => f64::from(g.int(1..=120u32)) / 3.0,
        2 => f64::from(g.int(1..=2000u32)),
        _ => {
            // Log-uniform over 1e-3..5e3.
            let e = -3.0 + g.f64() * (5000f64.log10() + 3.0);
            10f64.powf(e)
        }
    }
}

pub fn amount(g: &mut Source) -> Amount {
    Amount {
        value: value(g),
        unit: *g.pick(&UNITS),
    }
}

/// A scale factor: the people switch's (people / base servings) or any between ⅛ and 8.
pub fn factor(g: &mut Source) -> f64 {
    if g.bool() {
        f64::from(*g.pick(&PEOPLE)) / f64::from(g.int(1..=8u8))
    } else {
        0.125 + g.f64() * 7.875
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TwoFactors {
    pub amount: Amount,
    pub low: f64,
    pub high: f64,
}

/// An amount and two factors, `low <= high`.
pub fn two_factors(g: &mut Source) -> TwoFactors {
    let amount = amount(g);
    let (a, b) = (factor(g), factor(g));
    TwoFactors {
        amount,
        low: a.min(b),
        high: a.max(b),
    }
}
