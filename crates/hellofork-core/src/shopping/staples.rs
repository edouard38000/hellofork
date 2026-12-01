//! Pantry (Staple) detection, ported from the earlier shopping tool `src/shopping_list.py` (Staples).
//!
//! The built-in list (salt, pepper, water, cooking oils, butter, sugar, flour, baking soda and powder, vanilla
//! and common dried spices and herbs, in their usual spellings) plus the person's Pantry staples from Settings,
//! both compared after [`normalise_name`]. A Staple is still one behind words that only describe it ("cold
//! butter", "fine sea salt", "extra-virgin olive oil", "nonstick cooking spray", "oil for frying") and joined to
//! another by "and" ("salt and freshly ground black pepper"); words that make another product keep it on the
//! Order ("brown sugar", "sesame oil", "peanut butter", "bell pepper", "fresh oregano"). A name is a Staple when
//! any option it offers is one ("chicken broth or water": the person uses their own).
//!
//! the earlier recipe-video project's scaler staple matcher (`the earlier recipe-video project/scaler/lib.rs`, `is_plain_kind_of`) does the same job with a
//! shorter qualifier list; the earlier shopping tool's rules are a superset (options, "and", sprays, qualifier pairs), so
//! they are ported here and the earlier recipe-video project's accent folding idea is kept in `names::fold_accents`.

use std::collections::HashSet;
use std::sync::LazyLock;

use fancy_regex::Regex;

use super::names::{fold_accents, key, named_options, normalise_name};
use super::units::re;

/// Water in its usual spellings: a Staple, and the one nobody buys, so the Box leaves it out altogether (no
/// Pantry line, no Order line, no Store list line; ticket #114).
const WATER_SPELLINGS: &[&str] = &[
    "water",
    "cold water",
    "warm water",
    "hot water",
    "boiling water",
    "ice water",
    "lukewarm water",
];

const STAPLE_SPELLINGS: &[&str] = &[
    // salt and pepper
    "salt",
    "kosher salt",
    "sea salt",
    "table salt",
    "coarse salt",
    "salt and pepper",
    "salt & pepper",
    "pepper",
    "black pepper",
    "ground black pepper",
    "ground pepper",
    "fresh ground black pepper",
    "fresh ground pepper",
    "cracked black pepper",
    "white pepper",
    "black peppercorns",
    // oils and fats
    "oil",
    "vegetable oil",
    "olive oil",
    "extra virgin olive oil",
    "light olive oil",
    "canola oil",
    "cooking oil",
    "cooking spray",
    "nonstick cooking spray",
    "butter",
    "unsalted butter",
    "salted butter",
    "margarine",
    // baking
    "sugar",
    "white sugar",
    "granulated sugar",
    "flour",
    "all-purpose flour",
    "plain flour",
    "white flour",
    "seasoned flour",
    "baking soda",
    "bicarbonate of soda",
    "baking powder",
    "vanilla",
    "vanilla extract",
    "pure vanilla extract",
    // dried spices and herbs
    "garlic powder",
    "onion powder",
    "garlic salt",
    "onion salt",
    "paprika",
    "smoked paprika",
    "sweet paprika",
    "cumin",
    "ground cumin",
    "chili powder",
    "chilli powder",
    "cayenne",
    "cayenne pepper",
    "ground cayenne pepper",
    "ground red pepper",
    "red pepper flakes",
    "crushed red pepper",
    "crushed red pepper flakes",
    "oregano",
    "dried oregano",
    "dried basil",
    "dried thyme",
    "dried rosemary",
    "dried parsley",
    "dried dill",
    "dill weed",
    "italian seasoning",
    "bay leaf",
    "bay leaves",
    "cinnamon",
    "ground cinnamon",
    "nutmeg",
    "ground nutmeg",
    "ground ginger",
    "ground cloves",
    "allspice",
    "ground allspice",
    "turmeric",
    "ground turmeric",
    "curry powder",
    "ground coriander",
    "dry mustard",
    "mustard powder",
    "ground mustard",
    "seasoning salt",
    "seasoned salt",
];

/// Built-in Staples, already normalised (water included). The person extends them with their Pantry staples
/// (Settings).
pub static DEFAULT_STAPLES: LazyLock<HashSet<String>> = LazyLock::new(|| {
    STAPLE_SPELLINGS
        .iter()
        .chain(WATER_SPELLINGS)
        .map(|s| normalise_name(s))
        .collect()
});

/// The water spellings, normalised.
static WATER: LazyLock<HashSet<String>> =
    LazyLock::new(|| WATER_SPELLINGS.iter().map(|s| normalise_name(s)).collect());

/// Whether a Staple is water ("water", "boiling water", "a splash of water"): never on the Box.
pub fn is_water(staple: &Staple) -> bool {
    WATER.contains(&staple.key)
}

/// Words that describe a Staple without making it another product: "cold butter" is butter, "fine sea salt" is
/// salt, "a knob of butter" is butter.
const STAPLE_QUALIFIERS: &[&str] = &[
    "cold",
    "very",
    "chilled",
    "softened",
    "melted",
    "room temperature",
    "cubed",
    "filtered",
    "unsalted",
    "salted",
    "extra virgin",
    "virgin",
    "pure",
    "light",
    "mild",
    "neutral",
    "good quality",
    "good",
    "kosher",
    "sea",
    "coarse",
    "coarsely",
    "fine",
    "finely",
    "table",
    "flaky",
    "iodized",
    "fresh ground",
    "fresh cracked",
    "fresh grated",
    "ground",
    "cracked",
    "grated",
    "whole",
    "granulated",
    "white",
    "all purpose",
    "unbleached",
    "sifted",
    "additional",
    "extra",
    "more",
    "little",
    "drizzle of",
    "knob of",
    "pat of",
    "splash of",
    "pinch of",
    "dash of",
];

/// Any cooking spray is one: "nonstick cooking spray", "butter flavored cooking spray", "olive oil spray".
static COOKING_SPRAY_RE: LazyLock<Regex> =
    LazyLock::new(|| re(r"^(?:.*\s)?(?:cooking|nonstick|non stick|oil) spray$"));
static AND_RE: LazyLock<Regex> = LazyLock::new(|| re(r"\s+(?:and|&)\s+"));

/// A Staple an ingredient name offers: its key (what Box lines merge by) and the name it is shown by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staple {
    pub key: String,
    pub shown: String,
}

/// The Staple an option names: the option itself ("unsalted butter"), the option without the words that only
/// describe it ("cold butter" is "butter"), or Staples joined by "and" ("salt and freshly ground black pepper"
/// is "salt and black pepper").
fn staple(option: &str, staples: &HashSet<String>) -> Option<Staple> {
    let k = key(option);
    if staples.contains(&k) {
        return Some(Staple {
            key: k,
            shown: option.into(),
        });
    }
    if COOKING_SPRAY_RE.is_match(&k).unwrap_or(false) && staples.contains("cooking spray") {
        return Some(Staple {
            key: "cooking spray".into(),
            shown: "cooking spray".into(),
        });
    }
    let words: Vec<&str> = option.split_whitespace().collect();
    let shown = without_qualifiers(&words).join(" ");
    if !shown.is_empty() && staples.contains(&key(&shown)) {
        return Some(Staple {
            key: key(&shown),
            shown,
        });
    }
    let parts: Vec<String> = {
        let mut parts = Vec::new();
        let mut last = 0;
        for m in AND_RE.find_iter(&shown).flatten() {
            parts.push(shown[last..m.start()].to_string());
            last = m.end();
        }
        parts.push(shown[last..].to_string());
        parts
    };
    if parts.len() > 1 && parts.iter().all(|p| staple(p, staples).is_some()) {
        return Some(Staple {
            key: key(&shown),
            shown,
        });
    }
    None
}

/// Words shown, without those that only describe a Staple (compared folded).
fn without_qualifiers<'a>(words: &[&'a str]) -> Vec<&'a str> {
    let mut kept = Vec::new();
    let mut i = 0;
    while i < words.len() {
        if i + 1 < words.len()
            && STAPLE_QUALIFIERS
                .contains(&fold_accents(&format!("{} {}", words[i], words[i + 1])).as_str())
        {
            i += 2;
            continue;
        }
        if !STAPLE_QUALIFIERS.contains(&fold_accents(words[i]).as_str()) {
            kept.push(words[i]);
        }
        i += 1;
    }
    kept
}

/// Whether an option names a built-in Staple.
pub(crate) fn is_default_staple(option: &str) -> bool {
    staple(option, &DEFAULT_STAPLES).is_some()
}

/// The built-in Staples plus the person's own, normalised.
pub fn staple_set(extra: &[String]) -> HashSet<String> {
    let mut set = DEFAULT_STAPLES.clone();
    set.extend(
        extra
            .iter()
            .filter(|s| !s.trim().is_empty())
            .map(|s| normalise_name(s)),
    );
    set
}

/// The Staple the first option that is one names: a name offering a Staple is one.
pub fn staple_of(name: &str, staples: &HashSet<String>) -> Option<Staple> {
    named_options(name)
        .iter()
        .find_map(|option| staple(option, staples))
}

/// Whether an ingredient is a Pantry item by name: assumed at home, shown in the Box, left out of the Order.
pub fn is_staple(name: &str, extra: &[String]) -> bool {
    staple_of(name, &staple_set(extra)).is_some()
}
