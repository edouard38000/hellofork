//! Generated cook-step text for `scale_step_text`: anything at all built from the pieces its amount
//! pattern reads (numbers, fraction glyphs, ranges, unit words, package words, parentheses) mixed
//! with any characters; prose with numbers but no unit; prose with amounts written as the ladder
//! writes them; and one amount in any of the spellings steps use.

use std::ops::ControlFlow;

use ephyra::Source;
use hellofork_core::recipes::scale::kitchen_amount;
use hellofork_core::shopping::amount_label;
use hellofork_core::types::Unit;

use super::amounts;

/// A text made of pieces, and a factor.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub pieces: Vec<String>,
    pub factor: f64,
}

impl Text {
    pub fn text(&self) -> String {
        self.pieces.concat()
    }
}

pub fn shrink_text(t: &Text, visit: &mut dyn FnMut(Text) -> ControlFlow<()>) -> ControlFlow<()> {
    for i in 0..t.pieces.len() {
        let mut pieces = t.pieces.clone();
        pieces.remove(i);
        visit(Text {
            pieces,
            ..t.clone()
        })?;
    }
    if t.factor != 1.0 {
        visit(Text {
            factor: 1.0,
            ..t.clone()
        })?;
    }
    ControlFlow::Continue(())
}

/// What the amount pattern reads, and what it must not trip on.
const ANY_PIECES: &[&str] = &[
    "1",
    "2",
    "15",
    "0",
    "0.5",
    ".5",
    "1.",
    "1/2",
    "1-1/2",
    "1 1/2",
    "½",
    "1½",
    "⅓",
    "2 ⅞",
    "1/0",
    "0/0",
    "99999999999999999999999999",
    "-",
    "–",
    " to ",
    "(",
    ")",
    " ",
    "  ",
    "\t",
    "\n",
    "tbsp",
    "Tablespoons",
    "TBS",
    "tsp",
    "teaspoon",
    "cup",
    "cups",
    "oz",
    "fl oz",
    "fl. oz",
    "fluid ounces",
    "ounce",
    "lb",
    "lbs",
    "pounds",
    "g",
    "grams",
    "ml",
    "millilitres",
    "clove",
    "cloves",
    "can",
    "cans",
    "jar",
    "package",
    "box",
    ".",
    ",",
    "**",
    "°F",
    "inch",
    "minutes",
    "é",
    "日本",
    "🍅",
];

/// Any character at all, often from the planes recipes don't use.
fn any_char(g: &mut Source) -> char {
    loop {
        let c = match g.int(0..=2u8) {
            0 => g.int(0u32..=0x7f),
            1 => g.int(0x80u32..=0xffff),
            _ => g.int(0x1_0000u32..=0x10_ffff),
        };
        if let Some(c) = char::from_u32(c) {
            return c;
        }
    }
}

/// A factor: the people switch's, any between ⅛ and 8, or one far outside that.
fn any_factor(g: &mut Source) -> f64 {
    match g.int(0..=3u8) {
        0 => 1.0,
        1 => *g.pick(&[1e-9, 1e-3, 1e3, 1e9, 1e300, f64::MIN_POSITIVE]),
        _ => amounts::factor(g),
    }
}

pub fn any_text(g: &mut Source) -> Text {
    let n = g.int(0..=24usize);
    let pieces = (0..n)
        .map(|_| {
            if g.bool_with(0.2) {
                any_char(g).to_string()
            } else {
                g.pick(ANY_PIECES).to_string()
            }
        })
        .collect();
    Text {
        pieces,
        factor: any_factor(g),
    }
}

/// Step prose with numbers that are no amount: times, temperatures, sizes, plain counts, steps.
const PROSE: &[&str] = &[
    "Preheat the oven to",
    "425°F.",
    "Roast until browned,",
    "15 to 18 minutes.",
    "Dice the sweet potato into",
    "½-inch cubes.",
    "Thinly slice",
    "2 scallions.",
    "Use a 12-inch pan.",
    "Cook 1 minute more, then 30 seconds.",
    "Step 3:",
    "Plan for week 2026-W49.",
    "Halve 4 limes",
    "and add the **butter**.",
    "Let it rest 5-10 minutes.",
    "Serves 4.",
    "Stir.",
    "Season with salt and pepper.",
];

pub fn prose_without_units(g: &mut Source) -> Text {
    let n = g.int(1..=8usize);
    let pieces = (0..n)
        .map(|i| {
            let p = g.pick(PROSE).to_string();
            if i == 0 { p } else { format!(" {p}") }
        })
        .collect();
    Text {
        pieces,
        factor: amounts::factor(g),
    }
}

/// Units a step amount names: every contract unit the pattern reads.
const STEP_UNITS: [Unit; 10] = [
    Unit::G,
    Unit::Oz,
    Unit::Lb,
    Unit::Ml,
    Unit::FlOz,
    Unit::Cup,
    Unit::Tbsp,
    Unit::Tsp,
    Unit::Clove,
    Unit::Can,
];

/// Words that follow an amount in a step: never a package word.
const FOLLOWERS: &[&str] = &[
    " butter",
    " water.",
    " chicken broth",
    " **garlic**",
    ".",
    ",",
    " of rice",
];

/// Prose with amounts written as the ingredient list writes them: each one is already on the
/// ladder (`amount_label(kitchen_amount(..))`).
pub fn prose_with_labels(g: &mut Source) -> Text {
    let n = g.int(1..=6usize);
    let mut pieces = Vec::new();
    for i in 0..n {
        let sep = if i == 0 { "" } else { " " };
        if g.bool() {
            pieces.push(format!("{sep}{}", g.pick(PROSE)));
        } else {
            let (a, u) = kitchen_amount(amounts::value(g), *g.pick(&STEP_UNITS));
            pieces.push(format!(
                "{sep}Add {}{}",
                amount_label(a, u),
                g.pick(FOLLOWERS)
            ));
        }
    }
    Text {
        pieces,
        factor: 1.0,
    }
}

/// One amount written in a step, as the Agent writes them.
#[derive(Debug, Clone, PartialEq)]
pub struct OneAmount {
    /// "1-1/2", "1 1/2", "1½", "½", "1/2", "0.5" or "2".
    pub written: String,
    /// What `written` is worth.
    pub value: f64,
    /// "tbsp", "Tablespoons", "fl oz"...
    pub unit_word: &'static str,
    pub unit: Unit,
    pub follower: &'static str,
    pub factor: f64,
}

impl OneAmount {
    pub fn text(&self) -> String {
        format!("Add {} {}{}", self.written, self.unit_word, self.follower)
    }
}

const UNIT_WORDS: &[(&str, Unit)] = &[
    ("tbsp", Unit::Tbsp),
    ("Tablespoons", Unit::Tbsp),
    ("tablespoon", Unit::Tbsp),
    ("tsp", Unit::Tsp),
    ("teaspoons", Unit::Tsp),
    ("cup", Unit::Cup),
    ("cups", Unit::Cup),
    ("oz", Unit::Oz),
    ("ounces", Unit::Oz),
    ("fl oz", Unit::FlOz),
    ("fluid ounces", Unit::FlOz),
    ("lb", Unit::Lb),
    ("pounds", Unit::Lb),
    ("g", Unit::G),
    ("grams", Unit::G),
    ("ml", Unit::Ml),
    ("cloves", Unit::Clove),
    ("can", Unit::Can),
];

const GLYPHS: &[(&str, f64)] = &[
    ("½", 0.5),
    ("⅓", 1.0 / 3.0),
    ("⅔", 2.0 / 3.0),
    ("¼", 0.25),
    ("¾", 0.75),
    ("⅛", 0.125),
];

const FRACTIONS: &[(u32, u32)] = &[(1, 2), (1, 3), (2, 3), (1, 4), (3, 4), (1, 8)];

pub fn one_amount(g: &mut Source) -> OneAmount {
    let whole = g.int(0..=12u32);
    let (written, value) = match g.int(0..=5u8) {
        // "2"
        0 => {
            let w = whole.max(1);
            (w.to_string(), f64::from(w))
        }
        // "0.5", "1.25"
        1 => {
            let hundredths = g.int(1..=2000u32);
            let v = f64::from(hundredths) / 100.0;
            (format!("{v}"), v)
        }
        // "1½", "½"
        2 => {
            let (glyph, frac) = *g.pick(GLYPHS);
            if whole == 0 {
                (glyph.to_string(), frac)
            } else {
                (format!("{whole}{glyph}"), f64::from(whole) + frac)
            }
        }
        // "1/2"
        3 => {
            let (n, d) = *g.pick(FRACTIONS);
            (format!("{n}/{d}"), f64::from(n) / f64::from(d))
        }
        // "1 1/2", "1-1/2"
        _ => {
            let w = whole.max(1);
            let (n, d) = *g.pick(FRACTIONS);
            let sep = if g.bool() { " " } else { "-" };
            (
                format!("{w}{sep}{n}/{d}"),
                f64::from(w) + f64::from(n) / f64::from(d),
            )
        }
    };
    let (unit_word, unit) = *g.pick(UNIT_WORDS);
    OneAmount {
        written,
        value,
        unit_word,
        unit,
        follower: g.pick(FOLLOWERS),
        factor: amounts::factor(g),
    }
}

/// Step text as Agents write it: prose, amounts in any spelling, and ranges whose low end is the
/// lower ("1-2 tbsp", "1 to 1½ cups"). Not prose like "Step 2 - 1 cup", which `recipes/steps.rs`
/// documents it reads as a range (steps never write it).
pub fn realistic(g: &mut Source) -> Text {
    let n = g.int(1..=6usize);
    let pieces = (0..n)
        .map(|i| {
            let sep = if i == 0 { "" } else { " " };
            let piece = match g.int(0..=2u8) {
                0 => g.pick(PROSE).to_string(),
                1 => one_amount(g).text(),
                _ => {
                    let low = g.int(1..=8u32);
                    let high = low + g.int(1..=4u32);
                    let dash = *g.pick(&["-", " - ", "–", " to "]);
                    let (word, _) = *g.pick(UNIT_WORDS);
                    format!("Add {low}{dash}{high} {word}{}", g.pick(FOLLOWERS))
                }
            };
            format!("{sep}{piece}")
        })
        .collect();
    Text {
        pieces,
        factor: amounts::factor(g),
    }
}
