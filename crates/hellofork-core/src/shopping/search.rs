//! Instacart search phrases, ported from the earlier shopping tool `src/search_terms.py`, English only (the French
//! preparation, qualifier, "frais" and fat-level rules are dropped).
//!
//! [`product_name`]: the product a Box line names, as a store sells it, which is what the Order searches
//! Instacart for (`BoxLine.searchPhrase`):
//! - measurements go: "8 inch flour tortillas" -> "flour tortillas";
//! - preparation words opening the name go, also after "fresh", "frozen", "dried" or "canned": "chopped fresh
//!   cilantro" -> "fresh cilantro", "drained capers" -> "capers". Words that make another product stay: "diced
//!   tomatoes", "crushed pineapple", "sliced almonds";
//! - words that only say how the cook makes it go: "fresh lemon juice" -> "lemon juice", "dried chipotle
//!   powder" -> "chipotle powder"; recipe-site phrasing becomes the store's: "fast fry" -> "thin cut".
//!
//! [`search_terms`]: the product name, then the store's wording ("chipotle chile pepper"), then a broader term
//! without the words that only narrow a search ("lean ground chicken" -> "ground chicken").

use std::sync::LazyLock;

use fancy_regex::Regex;

use super::units::re;

/// Words that say what the cook does to an ingredient, never which product to buy: dropped when they open a name.
pub const PREPARATION_WORDS: &[&str] = &[
    "chopped",
    "minced",
    "cubed",
    "drained",
    "rinsed",
    "uncooked",
    "cooked",
    "precooked",
    "softened",
    "melted",
    "beaten",
    "whisked",
    "trimmed",
    "halved",
    "quartered",
    "julienned",
    "cored",
    "seeded",
    "deseeded",
    "mashed",
    "pureed",
    "puréed",
    "thawed",
    "defrosted",
    "packed",
    "sifted",
    "cut",
    "torn",
    "snipped",
    "divided",
    "scrubbed",
    "squeezed",
];

/// Words kept that may come before a preparation word: "fresh chopped parsley" -> "fresh parsley".
const BEFORE_PREPARATION: &[&str] = &["fresh", "frozen", "dried", "canned"];

/// Words that narrow a search without naming the food: the broader search term goes without them.
pub const NARROWING_WORDS: &[&str] = &[
    "fresh", "frozen", "dried", "dry", "canned", "raw", "ripe", "lean", "extra", "dark", "light",
    "red", "green", "yellow", "white", "black", "brown", "baby", "large", "medium", "small",
    "jumbo", "prepared", "deli", "organic", "plain", "regular", "salted", "unsalted",
];

/// A measurement in a name ("8 inch flour tortillas"), or a bare "inches" whose number went to the amount.
static MEASUREMENT_RE: LazyLock<Regex> =
    LazyLock::new(|| re(r"\b\d+(?:[./]\d+)?\s*(?:inch(?:es)?|in|cm)\b|\binch(?:es)?\b"));
static OF_RE: LazyLock<Regex> = LazyLock::new(|| re(r"^of\s+"));

/// Recipe phrasing -> the product as a store sells it, applied to the product name.
static PRODUCT_WORDING: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    vec![
        (re(r"\bfast fry\b"), "thin cut"),
        (re(r"^fresh (?=(?:\w+ )*(?:juice|bread ?crumbs?)$)"), ""),
        (re(r"\bdried (?=(?:\w+ )*(?:powder|flakes)$)"), ""),
    ]
});

/// How US stores name some products the recipe calls otherwise (McCormick's "Chipotle Chile Pepper"; "Asian
/// Style" vegetables): an extra search term.
static STORE_WORDING: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    vec![
        (
            re(r"\b(chipotle|ancho)(?: chile| chili)? powder\b"),
            "$1 chile pepper",
        ),
        (re(r"\boriental\b"), "asian"),
    ]
});

/// Words left joining nothing once the narrowing words are gone: "fresh and frozen peas" -> "peas".
static CONNECTOR_ENDS_RE: LazyLock<Regex> =
    LazyLock::new(|| re(r"^(?:(?:and|or|with|in|of)\b\s*)+|(?:\s*\b(?:and|or|with|in|of))+$"));

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The product a Box line names, as a store sells it: "chopped fresh cilantro" -> "fresh cilantro". The name
/// itself (lowercase, single spaces) when nothing applies, or when the rules would leave nothing.
pub fn product_name(name: &str) -> String {
    let plain = collapse(&name.to_lowercase());
    let mut text = collapse(&MEASUREMENT_RE.replace_all(&plain, " "));
    text = OF_RE.replace(&text, "").into_owned();
    let words: Vec<&str> = text.split_whitespace().collect();
    text = without_preparation(&words).join(" ");
    for (pattern, replacement) in PRODUCT_WORDING.iter() {
        text = collapse(&pattern.replace_all(&text, *replacement));
    }
    if text.is_empty() { plain } else { text }
}

/// The terms to search a store for, best first: the product name, the store's wording for it, then a broader
/// term. Each term once.
pub fn search_terms(name: &str) -> Vec<String> {
    let product = product_name(name);
    let mut terms = vec![product.clone()];
    for (pattern, replacement) in STORE_WORDING.iter() {
        let last = terms.last().expect("non-empty").clone();
        let worded = pattern.replace_all(&last, *replacement).into_owned();
        if worded != last {
            terms.push(worded);
        }
    }
    let broader = broader(&product);
    if !broader.is_empty() {
        terms.push(broader);
    }
    let mut seen = std::collections::HashSet::new();
    terms.retain(|t| seen.insert(t.clone()));
    terms
}

/// The product name without the words that only narrow a search.
fn broader(product: &str) -> String {
    let kept: Vec<&str> = product
        .split_whitespace()
        .filter(|w| !NARROWING_WORDS.contains(w))
        .collect();
    CONNECTOR_ENDS_RE
        .replace_all(&kept.join(" "), "")
        .into_owned()
}

/// The words without the preparation words opening them (and an "and" after one: "drained and rinsed black
/// beans"), keeping any of [`BEFORE_PREPARATION`] among them. Unchanged if no other word would be left.
fn without_preparation<'a>(words: &[&'a str]) -> Vec<&'a str> {
    let mut kept = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let word = words[i];
        if BEFORE_PREPARATION.contains(&word) {
            kept.push(word);
        } else if !(PREPARATION_WORDS.contains(&word)
            || (word == "and" && i > 0 && PREPARATION_WORDS.contains(&words[i - 1])))
        {
            break;
        }
        i += 1;
    }
    if i < words.len() {
        kept.extend_from_slice(&words[i..]);
        kept
    } else {
        words.to_vec()
    }
}
