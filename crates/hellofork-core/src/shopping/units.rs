//! Units and quantities, ported from the earlier shopping tool `src/shopping_list.py` (Units, Quantities), US and metric
//! spellings only.
//!
//! Mass (mg, g, kg, oz, lb) and volume (pinch, dash, tsp, tbsp, fl oz, cup, pint, quart, gallon, ml, cl, dl, l)
//! convert within their own dimension only; mass and volume are never converted into each other. Everything else
//! is a count unit (clove, can, package, head...). No unit, "each", "whole" or "piece" is a plain count (`None`).
//! A package size in parentheses wins: "2 (8 ounce) packages" and "1 can (15 oz)" become oz.

use std::sync::LazyLock;

use fancy_regex::Regex;

use super::names::singularise;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dimension {
    Mass,
    Volume,
    Count,
}

const TSP_ML: f64 = 4.928_921_593_75;

/// Canonical mass unit -> grams.
fn mass_factor(unit: &str) -> Option<f64> {
    Some(match unit {
        "mg" => 0.001,
        "g" => 1.0,
        "kg" => 1000.0,
        "oz" => 28.349_523_125,
        "lb" => 453.592_37,
        _ => return None,
    })
}

/// Canonical volume unit -> millilitres (US customary).
fn volume_factor(unit: &str) -> Option<f64> {
    Some(match unit {
        "pinch" => TSP_ML / 16.0,
        "dash" => TSP_ML / 8.0,
        "tsp" => TSP_ML,
        "tbsp" => TSP_ML * 3.0,
        "fl oz" => TSP_ML * 6.0,
        "cup" => TSP_ML * 48.0,
        "pint" => TSP_ML * 96.0,
        "quart" => TSP_ML * 192.0,
        "gallon" => TSP_ML * 768.0,
        "ml" => 1.0,
        "cl" => 10.0,
        "dl" => 100.0,
        "l" => 1000.0,
        _ => return None,
    })
}

fn alias(text: &str) -> Option<&'static str> {
    Some(match text {
        // mass
        "milligram" | "milligrams" => "mg",
        "gram" | "grams" | "gr" | "grm" => "g",
        "kilogram" | "kilograms" | "kgs" | "kilo" | "kilos" => "kg",
        "ounce" | "ounces" | "ozs" => "oz",
        "pound" | "pounds" | "lbs" => "lb",
        // volume
        "teaspoon" | "teaspoons" | "tsps" | "ts" | "tspn" => "tsp",
        "tablespoon" | "tablespoons" | "tbsps" | "tbs" | "tbl" | "tbls" | "tblsp" | "tbspn" => {
            "tbsp"
        }
        "cups" | "c" => "cup",
        "fluid ounce" | "fluid ounces" | "floz" | "fl ozs" => "fl oz",
        "pints" | "pt" | "pts" => "pint",
        "quarts" | "qt" | "qts" => "quart",
        "gallons" | "gal" | "gals" => "gallon",
        "milliliter" | "milliliters" | "millilitre" | "millilitres" | "mls" => "ml",
        "liter" | "liters" | "litre" | "litres" | "ltr" => "l",
        "pinches" => "pinch",
        "dashes" => "dash",
        // count units with abbreviated or irregular spellings
        "pkg" | "pkgs" | "pack" | "packs" | "packet" | "packets" | "packages" => "package",
        "tin" | "tins" => "can",
        _ => return None,
    })
}

/// Spellings that mean a plain count (unit `None`).
const PLAIN_COUNT: &[&str] = &[
    "each", "ea", "whole", "piece", "pieces", "pc", "pcs", "count", "ct", "item", "items",
];

/// Count units written between an amount and a name, so split off the name ("1 can black beans", "1 stick
/// butter"). Any other word stays in the name ("2 eggs").
pub const COUNT_UNITS: &[&str] = &[
    "bag",
    "bottle",
    "box",
    "bunch",
    "can",
    "carton",
    "clove",
    "container",
    "envelope",
    "head",
    "jar",
    "loaf",
    "package",
    "sheet",
    "slice",
    "sprig",
    "stalk",
    "stick",
    "tub",
];

/// The canonical spelling of a unit: "Tbsp." -> "tbsp", "ounces" -> "oz", "cloves" -> "clove".
///
/// `None` for a plain count (no unit, "each", "whole", "piece"). Case matters only for "T" (tablespoon) and
/// "t" (teaspoon). Unknown units are lowercased and singularised ("stalks" -> "stalk").
pub fn canonical_unit(raw: Option<&str>) -> Option<String> {
    let text = raw?.trim().trim_end_matches('.').trim();
    if text == "T" {
        return Some("tbsp".into());
    }
    if text == "t" {
        return Some("tsp".into());
    }
    let text = text.to_lowercase().replace('.', " ");
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() || PLAIN_COUNT.contains(&text.as_str()) {
        return None;
    }
    if mass_factor(&text).is_some() || volume_factor(&text).is_some() {
        return Some(text);
    }
    if let Some(unit) = alias(&text) {
        return Some(unit.into());
    }
    Some(singularise(&text))
}

/// Mass, volume or count, for a canonical unit.
pub fn dimension_of(unit: Option<&str>) -> Dimension {
    match unit {
        Some(u) if mass_factor(u).is_some() => Dimension::Mass,
        Some(u) if volume_factor(u).is_some() => Dimension::Volume,
        _ => Dimension::Count,
    }
}

/// A canonical unit's size in its dimension's base unit (grams, millilitres); 1 for a count unit.
pub fn factor(unit: Option<&str>) -> f64 {
    unit.and_then(|u| mass_factor(u).or_else(|| volume_factor(u)))
        .unwrap_or(1.0)
}

/// An amount in its dimension's base unit: grams for mass, millilitres for volume, the count unit for counts.
#[derive(Debug, Clone, PartialEq)]
pub struct Measure {
    pub quantity: f64,
    pub dimension: Dimension,
    /// "g", "ml", or the count unit (`None` for a plain count).
    pub unit: Option<String>,
}

pub fn to_measure(quantity: f64, unit: Option<&str>) -> Measure {
    let canon = canonical_unit(unit);
    let dimension = dimension_of(canon.as_deref());
    let base = match dimension {
        Dimension::Mass => Some("g".to_string()),
        Dimension::Volume => Some("ml".to_string()),
        Dimension::Count => canon.clone(),
    };
    Measure {
        quantity: quantity * factor(canon.as_deref()),
        dimension,
        unit: base,
    }
}

// --- Quantities ------------------------------------------------------------

pub(crate) const UNICODE_FRACTIONS: &[(char, &str)] = &[
    ('½', "1/2"),
    ('⅓', "1/3"),
    ('⅔', "2/3"),
    ('¼', "1/4"),
    ('¾', "3/4"),
    ('⅕', "1/5"),
    ('⅖', "2/5"),
    ('⅗', "3/5"),
    ('⅘', "4/5"),
    ('⅙', "1/6"),
    ('⅚', "5/6"),
    ('⅐', "1/7"),
    ('⅛', "1/8"),
    ('⅜', "3/8"),
    ('⅝', "5/8"),
    ('⅞', "7/8"),
    ('⅑', "1/9"),
    ('⅒', "1/10"),
];

fn word_number(word: &str) -> Option<f64> {
    Some(match word {
        "a" | "an" | "one" => 1.0,
        "two" => 2.0,
        "three" => 3.0,
        "four" => 4.0,
        "five" => 5.0,
        "six" => 6.0,
        "seven" => 7.0,
        "eight" => 8.0,
        "nine" => 9.0,
        "ten" => 10.0,
        "eleven" => 11.0,
        "twelve" => 12.0,
        "half" => 0.5,
        "dozen" => 12.0,
        _ => return None,
    })
}

const NUM: &str = r"(?:\d+\s+\d+/\d+|\d+-\d+/\d+|\d+/\d+|\d*\.\d+|\d+)";

pub(crate) fn re(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap_or_else(|e| panic!("bad regex {pattern}: {e}"))
}

static AMOUNT_RE: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"(?i)^({NUM})(?:\s*(?:-|to|or)\s*({NUM}))?(?![\d/.])\s*(.*)$"
    ))
});
static WORD_RE: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^([a-z]+)\b\s*(.*)$"));
static DOZEN_RE: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^dozen\b"));
static PACKAGED_RE: LazyLock<Regex> = LazyLock::new(|| re(r"\(\s*([^)]*?)\s*\)"));
static MIXED_RE: LazyLock<Regex> = LazyLock::new(|| re(r"^(\d+)[\s-]+(\d+)/(\d+)$"));
static FRACTION_RE: LazyLock<Regex> = LazyLock::new(|| re(r"^(\d+)/(\d+)$"));

/// Unicode fractions spelled out, dashes made plain, whitespace collapsed.
fn prepare(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match UNICODE_FRACTIONS.iter().find(|(f, _)| *f == c) {
            Some((_, frac)) => {
                out.push(' ');
                out.push_str(frac);
            }
            None => out.push(match c {
                '⁄' => '/',
                '–' | '—' => '-',
                other => other,
            }),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn number(token: &str) -> Option<f64> {
    let token = token.trim();
    let int = |s: &str| s.parse::<f64>().ok();
    if let Ok(Some(c)) = MIXED_RE.captures(token) {
        let (whole, num, den) = (int(&c[1])?, int(&c[2])?, int(&c[3])?);
        return (den != 0.0).then_some(whole + num / den);
    }
    if let Ok(Some(c)) = FRACTION_RE.captures(token) {
        let (num, den) = (int(&c[1])?, int(&c[2])?);
        return (den != 0.0).then_some(num / den);
    }
    token.parse::<f64>().ok()
}

/// (leading quantity, rest of the text). Ranges give their upper bound, so the person never buys too little.
pub(crate) fn split_amount(text: &str) -> (Option<f64>, String) {
    let text = prepare(text);
    if let Ok(Some(c)) = AMOUNT_RE.captures(&text) {
        let value = match c.get(2) {
            Some(high) => number(high.as_str()),
            None => number(&c[1]),
        };
        return (value, c[3].trim().to_string());
    }
    if let Ok(Some(c)) = WORD_RE.captures(&text) {
        let first = c[1].to_lowercase();
        if let Some(value) = word_number(&first) {
            let rest = c[2].trim();
            if (first == "a" || first == "an") && DOZEN_RE.is_match(rest).unwrap_or(false) {
                return (Some(12.0), rest[5..].trim().to_string());
            }
            return (Some(value), rest.to_string());
        }
    }
    (None, text)
}

/// A bare quantity: "1/2" -> 0.5, "1 1/2" -> 1.5, "½" -> 0.5, "2-3" -> 3.0. `None` if unparseable.
pub fn parse_quantity(text: &str) -> Option<f64> {
    let (value, rest) = split_amount(text);
    match value {
        Some(v) if rest.is_empty() && v > 0.0 => Some(v),
        _ => None,
    }
}

/// A quantity with an optional unit: "1 1/2 cups" -> (1.5, "cup"), "2 (8 ounce) packages" -> (16.0, "oz").
///
/// The quantity is `None` when it can't be read; the unit is canonical (see [`canonical_unit`]).
pub fn parse_amount(text: &str) -> (Option<f64>, Option<String>) {
    if text.trim().is_empty() {
        return (None, None);
    }
    let (value, mut rest) = split_amount(text);
    let Some(value) = value.filter(|v| *v > 0.0) else {
        return (None, None);
    };
    if let Ok(Some(packaged)) = PACKAGED_RE.captures(&rest) {
        let (inner_value, inner_rest) = split_amount(&packaged[1]);
        let inner_unit = if inner_rest.is_empty() {
            None
        } else {
            canonical_unit(Some(&inner_rest))
        };
        if let Some(inner) = inner_value.filter(|v| *v != 0.0)
            && dimension_of(inner_unit.as_deref()) != Dimension::Count
        {
            return (Some(value * inner), inner_unit);
        }
        let whole = packaged.get(0).expect("group 0");
        rest = format!("{} {}", &rest[..whole.start()], &rest[whole.end()..])
            .trim()
            .to_string();
    }
    let unit = if rest.is_empty() {
        None
    } else {
        canonical_unit(Some(&rest))
    };
    (Some(value), unit)
}

/// A Store product size such as "16 oz", "1 lb", "64 fl oz", "12 ct" as a [`Measure`]; `None` if unreadable.
pub fn parse_size(text: &str) -> Option<Measure> {
    let (value, unit) = parse_amount(text);
    value.map(|v| to_measure(v, unit.as_deref()))
}

/// An ingredient line as a recipe page writes it: "2 tablespoons unsalted butter, softened" -> (2, "tbsp",
/// "unsalted butter, softened"); "1 (6 ounce) box stuffing mix" -> (6, "oz", "stuffing mix"); "a knob of
/// butter" -> (1, None, "knob of butter"). Replaces the earlier shopping tool's `recipe_pages.parse_ingredient_line`
/// (not lifted): the amount, then a unit when one follows (two words, then one), then the name.
pub fn parse_ingredient_line(text: &str) -> (Option<f64>, Option<String>, String) {
    let (value, rest) = split_amount(text);
    let Some(mut value) = value.filter(|v| *v > 0.0) else {
        return (None, None, text.trim().to_string());
    };
    let mut rest = rest;
    let mut unit = None;
    if rest.starts_with('(')
        && let Ok(Some(packaged)) = PACKAGED_RE.captures(&rest)
    {
        let (inner_value, inner_rest) = split_amount(&packaged[1]);
        let inner_unit = canonical_unit(Some(&inner_rest)).filter(|_| !inner_rest.is_empty());
        if let Some(inner) = inner_value
            && dimension_of(inner_unit.as_deref()) != Dimension::Count
        {
            value *= inner;
            unit = inner_unit;
            let end = packaged.get(0).expect("group 0").end();
            rest = rest[end..].trim().to_string();
        }
    }
    let mut words: Vec<&str> = rest.split_whitespace().collect();
    for count in [2, 1] {
        if words.len() <= count {
            continue;
        }
        let candidate = canonical_unit(Some(&words[..count].join(" ")));
        if let Some(u) = candidate
            && (dimension_of(Some(&u)) != Dimension::Count || COUNT_UNITS.contains(&u.as_str()))
        {
            words.drain(..count);
            // A package size already gave the unit: "1 (6 ounce) box" is 6 oz.
            if unit.is_none() {
                unit = Some(u);
            }
            break;
        }
    }
    let name = words.join(" ");
    let name = name.strip_prefix("of ").unwrap_or(&name).to_string();
    (Some(value), unit, name)
}
