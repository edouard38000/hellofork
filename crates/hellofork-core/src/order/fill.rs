//! The Fill List: what the Order run quick-adds to the Instacart cart, one entry per distinct query.
//!
//! Lifted from the earlier shopping tool `src/cart_fill.py` (ADR-0006 and its amendments, #114 to #139), ported to Rust:
//! `clean_query` (preparation, form, peel, filler words, "whole", the bell pepper rule), `fill_line` (count and
//! `needs`) and `_listed` (Order lines giving one query go in as one line). The rules were tuned on three live
//! fills at Target (2026-W46 to W48); `tests/it/order.rs` replays those weeks' Fill Lists as golden tests.
//!
//! - `query`: the name cleaned for a store's search: "chopped fresh cilantro" is "fresh cilantro", "garlic clove"
//!   "garlic", "fresh dill leaves" "fresh dill", "whole chicken breasts" "chicken breasts", "lemon slice" "lemon",
//!   "orange rind" "orange", "any kind cream soup" "cream soup". A "red pepper" that is the vegetable (a count, a
//!   cup, a weight, or "bell" in its name) is "red bell pepper"; a spoonful of it is the spice.
//! - `count`: for a plain count of produce sold one by one (lemons, limes, onions...), its number rounded up;
//!   every other line goes in as 1, since Instacart sells it in packs.
//! - `needs`: for those other lines, the amount the Recipes need ("2 lb", "24"), for the person to set in the
//!   cart before paying; left out when one product covers it (a plain count of at most 1, a volume of at most 1
//!   cup, up to 12 cloves or sprigs).
//! - Lines giving one query go in as one: quick-add can't add one product twice (on W46 the second "onion" landed
//!   on the first and left the cart as it was). The sum of their counts when each is produce sold by the piece,
//!   else 1 with the `needs` of those that have one ("1.5 cup + 2 cup").
//!
//! Instacart picks the product for each query; the Agent never does.

use std::sync::LazyLock;

use fancy_regex::Regex;
use serde::{Deserialize, Serialize};

use crate::shopping::units::{Dimension, canonical_unit, to_measure};
use crate::shopping::{fold_accents, names::singularise};

/// One thing to buy, as the Fill List rules read it: the name searched for, its amount and its unit as written
/// ("clove", "cup", "lb"; `None` or "each" for a plain count).
#[derive(Debug, Clone, PartialEq)]
pub struct FillSource {
    /// The Box line id it comes from (empty in the golden tests).
    pub line_id: String,
    pub name: String,
    pub quantity: Option<f64>,
    pub unit: Option<String>,
}

impl FillSource {
    pub fn new(name: &str, quantity: Option<f64>, unit: Option<&str>) -> Self {
        Self {
            line_id: String::new(),
            name: name.to_string(),
            quantity,
            unit: unit.map(String::from),
        }
    }
}

/// One entry of the Fill List: what quick-add looks for, how many to add, the amount to set by hand, and the
/// Box lines it stands for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FillLine {
    pub query: String,
    pub count: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needs: Option<String>,
    /// The Box lines this entry went in for, in the Box's order.
    #[serde(skip)]
    pub line_ids: Vec<String>,
}

/// Produce a store sells one by one, loose: a plain count of it is a number of products (the earlier shopping tool's list,
/// whole names as [`norm`] writes them).
const PIECE_PRODUCE: &[&str] = &[
    "apple",
    "avocado",
    "bell pepper",
    "cucumber",
    "eggplant",
    "grapefruit",
    "green bell pepper",
    "lemon",
    "lime",
    "mango",
    "onion",
    "orange",
    "orange bell pepper",
    "peach",
    "pear",
    "red bell pepper",
    "red onion",
    "sweet onion",
    "white onion",
    "yellow bell pepper",
    "yellow onion",
    "zucchini",
];
const PIECE_QUALIFIERS: &[&str] = &["fresh ", "ripe "];

/// Words before the product that say how the Recipe prepares it, not what a store sells.
const PREPARATION_WORDS: &[&str] = &[
    "chopped", "diced", "firm", "fresh", "grated", "minced", "shredded", "whole",
];

/// The products a store sells prepared that way, by their last word: the word stays before them.
fn sold_prepared(word: &str) -> &'static [&'static str] {
    match word {
        "diced" => &["tomato"],
        "firm" => &["tofu"],
        "fresh" => &["mozzarella", "pasta", "sprout"],
        "grated" => &["cheese", "parmesan"],
        "minced" => &["garlic"],
        "shredded" => &[
            "cabbage",
            "carrot",
            "cheddar",
            "cheese",
            "coconut",
            "lettuce",
            "mozzarella",
            "parmesan",
        ],
        _ => &[],
    }
}

/// Herbs and ginger, sold fresh and dried: "fresh" stays in a name with one of them as any word.
const SOLD_FRESH_AND_DRIED: &[&str] = &[
    "basil", "chervil", "chive", "cilantro", "dill", "ginger", "herb", "mint", "oregano",
    "parsley", "rosemary", "sage", "tarragon", "thyme",
];
const SOLD_WHOLE_BEFORE: &[&str] = &["grain", "milk", "wheat"];
const SOLD_WHOLE_ALONE: &[&str] = &["chicken"];
/// A last word naming a part of the product a store doesn't sell by ("garlic clove", "orange zest").
const FORM_WORDS: &[&str] = &["clove", "cloves", "zest"];
const PEEL_WORDS: &[&str] = &["peel", "rind"];
const CITRUS: &[&str] = &[
    "clementine",
    "grapefruit",
    "lemon",
    "lime",
    "orange",
    "tangerine",
];
const PEPPER_COLOURS: &[&str] = &["green", "orange", "red", "yellow"];
const PEPPER_AS_SOLD: &[&str] = &[
    "cracked", "crushed", "dried", "dry", "flaked", "ground", "powdered", "roasted",
];
const SPOON_UNITS: &[&str] = &["dash", "pinch", "tbsp", "tsp"];
const LEAF_FORM_WORDS: &[&str] = &["leaf", "sprig"];
const CUT_PIECE_WORDS: &[&str] = &["slice", "wedge"];
const SOLD_SLICED: &[&str] = &["bread", "cheese"];
/// Count units naming a part of one product: a head of garlic, a bunch of herbs covers up to 12 of them.
const PART_UNITS: &[&str] = &["clove", "leaf", "slice", "sprig", "stalk"];
const PARTS_ONE_COVERS: f64 = 12.0;

/// Words leaving the choice to the shopper: "any kind cream soup", "cream soup, any kind".
static FILLER_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i),?\s*\bany\s+(?:kind|sort|type|variety)s?(?:\s+of)?\b,?")
        .expect("filler regex")
});
static WORD_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[a-z]+").expect("word regex"));

/// A name for comparing: lowercase, accents folded, single spaces, last word singular ("Tomatoes" -> "tomato").
pub fn norm(text: &str) -> String {
    let folded = fold_accents(text);
    singularise(&folded.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn has(list: &[&str], word: &str) -> bool {
    list.contains(&word)
}

/// The name a line is bought under: its first option, without notes ("garlic" for "garlic / garlic cloves").
fn ingredient(name: &str) -> &str {
    let first = name.split(" / ").next().unwrap_or(name);
    first.split(" (").next().unwrap_or(first).trim()
}

/// An ingredient's name as a shopper searches a store for it (see the module docs). The product word, the last
/// one left, always stays.
pub fn clean_query(name: &str) -> String {
    let without_filler = FILLER_RE.replace_all(name, " ");
    let trimmed = without_filler.trim_matches(|c: char| c == ' ' || c == ',');
    let source = if trimmed.is_empty() { name } else { trimmed };
    let mut words: Vec<&str> = source.split_whitespace().collect();
    if ends_in_form_word(&words) {
        words.pop();
    }
    let Some((last, rest)) = words.split_last() else {
        return String::new();
    };
    let mut kept: Vec<&str> = rest
        .iter()
        .enumerate()
        .filter(|(i, word)| !preparation(word, &words[i + 1..]))
        .map(|(_, w)| *w)
        .collect();
    kept.push(last);
    kept.join(" ")
}

fn ends_in_form_word(words: &[&str]) -> bool {
    words.len() > 1 && form_word(words[words.len() - 1], words[words.len() - 2])
}

fn cut_piece_dropped(name: &str) -> bool {
    let words: Vec<&str> = name.split_whitespace().collect();
    ends_in_form_word(&words) && has(CUT_PIECE_WORDS, &norm(words[words.len() - 1]))
}

fn form_word(word: &str, before: &str) -> bool {
    if has(FORM_WORDS, &word.to_lowercase()) {
        return true;
    }
    let (word, before) = (norm(word), norm(before));
    (has(LEAF_FORM_WORDS, &word) && has(SOLD_FRESH_AND_DRIED, &before))
        || (has(CUT_PIECE_WORDS, &word) && !has(SOLD_SLICED, &before))
        || (has(PEEL_WORDS, &word) && has(CITRUS, &before))
}

fn preparation(word: &str, after: &[&str]) -> bool {
    let word = word.to_lowercase();
    if !has(PREPARATION_WORDS, &word) {
        return false;
    }
    if word == "whole" {
        return !sold_whole(after);
    }
    if word == "fresh" && after.iter().any(|w| has(SOLD_FRESH_AND_DRIED, &norm(w))) {
        return false;
    }
    let last = after.last().map(|w| norm(w)).unwrap_or_default();
    !sold_prepared(&word).contains(&last.as_str())
}

fn sold_whole(after: &[&str]) -> bool {
    let Some(first) = after.first().map(|w| norm(w)) else {
        return false;
    };
    has(SOLD_WHOLE_BEFORE, &first) || (after.len() == 1 && has(SOLD_WHOLE_ALONE, &first))
}

/// What quick-add looks for to buy `source`: its name cleaned, saying "bell" for a pepper that is the vegetable.
pub fn query_of(source: &FillSource) -> String {
    bell_pepper(&clean_query(ingredient(&source.name)), source)
}

fn bell_pepper(query: &str, source: &FillSource) -> String {
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.len() < 2
        || !has(PEPPER_COLOURS, &words[words.len() - 2].to_lowercase())
        || norm(words[words.len() - 1]) != "pepper"
    {
        return query.to_string();
    }
    let as_sold = words[..words.len() - 2]
        .iter()
        .any(|w| has(PEPPER_AS_SOLD, &w.to_lowercase()));
    if as_sold || !means_the_vegetable(source) {
        return query.to_string();
    }
    let mut out: Vec<&str> = words[..words.len() - 1].to_vec();
    out.push("bell");
    out.push(words[words.len() - 1]);
    out.join(" ")
}

fn means_the_vegetable(source: &FillSource) -> bool {
    let lower = source.name.to_lowercase();
    if WORD_RE
        .find_iter(&lower)
        .filter_map(|m| m.ok())
        .any(|m| m.as_str() == "bell")
    {
        return true;
    }
    source.quantity.is_some()
        && !canonical_unit(source.unit.as_deref()).is_some_and(|u| has(SPOON_UNITS, u.as_str()))
}

fn amounts_in_name(source: &FillSource) -> bool {
    source.quantity.is_none() && source.name.contains(" / ") && source.name.contains('(')
}

fn plain_count(source: &FillSource) -> bool {
    canonical_unit(source.unit.as_deref()).is_none() && !amounts_in_name(source)
}

fn cut_pieces(source: &FillSource) -> bool {
    plain_count(source) && cut_piece_dropped(ingredient(&source.name))
}

fn sold_by_the_piece(query: &str) -> bool {
    let mut name = norm(query);
    for q in PIECE_QUALIFIERS {
        if let Some(rest) = name.strip_prefix(q) {
            name = rest.to_string();
        }
    }
    has(PIECE_PRODUCE, &name)
}

fn by_the_piece(source: &FillSource) -> bool {
    plain_count(source)
        && sold_by_the_piece(&query_of(source))
        && !cut_piece_dropped(ingredient(&source.name))
}

fn one_product_covers(source: &FillSource) -> bool {
    let Some(quantity) = source.quantity else {
        return false;
    };
    if amounts_in_name(source) {
        return false;
    }
    let total = to_measure(quantity, source.unit.as_deref());
    if total.dimension == Dimension::Volume {
        return total.quantity <= to_measure(1.0, Some("cup")).quantity + 1e-9;
    }
    total
        .unit
        .as_deref()
        .is_some_and(|u| has(PART_UNITS, u) && total.quantity <= PARTS_ONE_COVERS + 1e-9)
}

/// "2", "0.38", "2.67": a quantity as Python's `f"{round(q, 2):g}"` writes it.
fn number(q: f64) -> String {
    let rounded = (q * 100.0).round() / 100.0;
    let text = format!("{rounded:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn needs(source: &FillSource) -> Option<String> {
    if amounts_in_name(source) {
        return Some(source.name.clone());
    }
    let quantity = source.quantity?;
    let unit = source
        .unit
        .as_deref()
        .filter(|u| canonical_unit(Some(u)).is_some());
    Some(match unit {
        Some(u) => format!("{} {u}", number(quantity)),
        None => number(quantity),
    })
}

/// One source as quick-add takes it on its own.
pub fn fill_line(source: &FillSource) -> FillLine {
    let query = query_of(source);
    let pieces = ((source.quantity.unwrap_or(1.0)) - 1e-9).ceil().max(1.0) as u32;
    let line = |count, needs| FillLine {
        query: query.clone(),
        count,
        needs,
        line_ids: vec![source.line_id.clone()],
    };
    if by_the_piece(source) || (plain_count(source) && pieces == 1) {
        return line(pieces, None);
    }
    if cut_pieces(source) || one_product_covers(source) {
        return line(1, None);
    }
    line(1, needs(source))
}

/// The one entry for the sources giving one query, under the first one's query.
fn listed(group: &[&FillSource]) -> FillLine {
    let entries: Vec<FillLine> = group.iter().map(|s| fill_line(s)).collect();
    let line_ids = group.iter().map(|s| s.line_id.clone()).collect();
    if entries.len() == 1 {
        return entries.into_iter().next().expect("one entry");
    }
    let query = entries[0].query.clone();
    if group.iter().all(|s| by_the_piece(s) || cut_pieces(s)) {
        let pieces: u32 = group
            .iter()
            .zip(&entries)
            .filter(|(s, _)| by_the_piece(s))
            .map(|(_, e)| e.count)
            .sum();
        return FillLine {
            query,
            count: pieces.max(1),
            needs: None,
            line_ids,
        };
    }
    let needs: Vec<&str> = entries.iter().filter_map(|e| e.needs.as_deref()).collect();
    FillLine {
        query,
        count: 1,
        needs: (!needs.is_empty()).then(|| needs.join(" + ")),
        line_ids,
    }
}

/// The Fill List: one entry per distinct query ("tomatoes" and "Tomato" are one), in the sources' order.
pub fn fill_list(sources: &[FillSource]) -> Vec<FillLine> {
    let mut keys: Vec<String> = Vec::new();
    let mut groups: Vec<Vec<&FillSource>> = Vec::new();
    for source in sources {
        let key = norm(&query_of(source));
        match keys.iter().position(|k| *k == key) {
            Some(i) => groups[i].push(source),
            None => {
                keys.push(key);
                groups.push(vec![source]);
            }
        }
    }
    groups.iter().map(|g| listed(g)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(name: &str, q: Option<f64>, unit: Option<&str>) -> FillLine {
        let mut l = fill_line(&FillSource::new(name, q, unit));
        l.line_ids.clear();
        l
    }

    fn entry(query: &str, count: u32, needs: Option<&str>) -> FillLine {
        FillLine {
            query: query.into(),
            count,
            needs: needs.map(String::from),
            line_ids: Vec::new(),
        }
    }

    #[test]
    fn produce_by_the_piece_counts_everything_else_goes_in_as_one() {
        assert_eq!(
            line("onions", Some(2.0), Some("whole")),
            entry("onions", 2, None)
        );
        assert_eq!(line("lemons", Some(3.0), None), entry("lemons", 3, None));
        assert_eq!(
            line("eggs", Some(6.0), Some("each")),
            entry("eggs", 1, Some("6"))
        );
        assert_eq!(line("apple", Some(1.5), None), entry("apple", 2, None));
        assert_eq!(
            line("avocado", Some(0.25), Some("Each")),
            entry("avocado", 1, None)
        );
        assert_eq!(line("mango", None, None), entry("mango", 1, None));
        assert_eq!(
            line("chicken thighs", Some(2.0), Some("lb")),
            entry("chicken thighs", 1, Some("2 lb"))
        );
        assert_eq!(
            line("garlic", Some(3.0), Some("clove")),
            entry("garlic", 1, None)
        );
        assert_eq!(
            line("parsley", Some(4.0), Some("bunch")),
            entry("parsley", 1, Some("4 bunch"))
        );
        assert_eq!(
            line("cream", Some(4.0 / 3.0), Some("cup")),
            entry("cream", 1, Some("1.33 cup"))
        );
        assert_eq!(
            line("spinach / fresh spinach", Some(100.0), Some("g")),
            entry("spinach", 1, Some("100 g"))
        );
    }

    #[test]
    fn small_spoon_and_cup_amounts_are_covered_weights_never() {
        assert_eq!(
            line("hot sauce", Some(0.125), Some("tsp")),
            entry("hot sauce", 1, None)
        );
        assert_eq!(
            line("sour cream", Some(0.25), Some("cup")),
            entry("sour cream", 1, None)
        );
        assert_eq!(
            line("thyme", Some(12.0), Some("sprigs")),
            entry("thyme", 1, None)
        );
        assert_eq!(
            line("chicken broth", Some(1.5), Some("cup")),
            entry("chicken broth", 1, Some("1.5 cup"))
        );
        assert_eq!(
            line("cheddar cheese", Some(0.5), Some("oz")),
            entry("cheddar cheese", 1, Some("0.5 oz"))
        );
        assert_eq!(
            line("garlic", Some(14.0), Some("cloves")),
            entry("garlic", 1, Some("14 cloves"))
        );
        assert_eq!(
            line("canned tomatoes", Some(2.0), Some("can")),
            entry("canned tomatoes", 1, Some("2 can"))
        );
    }

    #[test]
    fn cut_pieces_go_in_as_one_of_the_product() {
        assert_eq!(
            line("lemon slices", Some(4.0), None),
            entry("lemon", 1, None)
        );
        assert_eq!(line("lime wedges", Some(8.0), None), entry("lime", 1, None));
        assert_eq!(
            line("cheese slices", Some(4.0), None),
            entry("cheese slices", 1, Some("4"))
        );
        let merged = fill_list(&[
            FillSource::new("lemon slices", Some(4.0), None),
            FillSource::new("lemons", Some(2.0), None),
            FillSource::new("lemon wedge", Some(1.0), None),
        ]);
        assert_eq!(merged.len(), 1);
        assert_eq!((merged[0].query.as_str(), merged[0].count), ("lemon", 2));
    }

    #[test]
    fn lines_giving_one_query_go_in_as_one() {
        let list = fill_list(&[
            FillSource::new("onion", Some(1.0), None),
            FillSource::new("tomatoes", Some(2.0), None),
            FillSource::new("onion / yellow onion", Some(2.0), Some("whole")),
            FillSource::new("chicken broth", Some(1.5), Some("cup")),
            FillSource::new("tomatoes", Some(1.0), Some("cup")),
            FillSource::new("chicken broth", Some(2.0), Some("cup")),
            FillSource::new("Tomato", Some(0.5), None),
            FillSource::new("sour cream", Some(0.25), Some("cup")),
            FillSource::new("sour cream", Some(0.5), Some("cup")),
        ]);
        let got: Vec<(String, u32, Option<String>)> = list
            .into_iter()
            .map(|l| (l.query, l.count, l.needs))
            .collect();
        assert_eq!(
            got,
            vec![
                ("onion".into(), 3, None),
                ("tomatoes".into(), 1, Some("2".into())),
                ("chicken broth".into(), 1, Some("1.5 cup + 2 cup".into())),
                ("sour cream".into(), 1, None),
            ]
        );
    }

    #[test]
    fn queries_drop_preparation_words_but_never_the_product() {
        for (name, query) in [
            ("chopped fresh cilantro", "fresh cilantro"),
            ("diced red pepper", "red bell pepper"),
            ("garlic clove", "garlic"),
            ("fresh lemon juice", "lemon juice"),
            ("grated jicama", "jicama"),
            ("fresh firm fish fillets", "fish fillets"),
            ("orange zest", "orange"),
            ("Shredded Cooked Turkey", "Cooked Turkey"),
            ("sliced mushrooms", "sliced mushrooms"),
            ("shredded cheese", "shredded cheese"),
            ("grated parmesan cheese", "grated parmesan cheese"),
            ("diced tomatoes", "diced tomatoes"),
            ("extra firm tofu", "extra firm tofu"),
            ("fresh mozzarella", "fresh mozzarella"),
            ("fresh basil", "fresh basil"),
            ("grated fresh ginger", "fresh ginger"),
            ("fresh", "fresh"),
            ("zest", "zest"),
            ("fresh dill leaves", "fresh dill"),
            ("fresh thyme sprigs", "fresh thyme"),
            ("chopped fresh parsley sprig", "fresh parsley"),
            ("fresh bean sprout", "fresh bean sprout"),
            ("cilantro leaf", "cilantro"),
            ("lettuce leaves", "lettuce leaves"),
            ("bay leaf", "bay leaf"),
            ("fresh spinach leaves", "spinach leaves"),
            ("whole chicken breasts", "chicken breasts"),
            ("whole chicken", "whole chicken"),
            ("whole milk ricotta", "whole milk ricotta"),
            ("whole wheat flour", "whole wheat flour"),
            ("whole grain mustard", "whole grain mustard"),
            ("whole tomatoes", "tomatoes"),
            ("whole", "whole"),
            ("lemon slices", "lemon"),
            ("fresh lemon slices", "lemon"),
            ("lime wedge", "lime"),
            ("provolone cheese slice", "provolone cheese slice"),
            ("bread slices", "bread slices"),
            ("pizza slice", "pizza"),
            ("minced green onions", "green onions"),
            ("minced garlic", "minced garlic"),
            ("minced fresh garlic", "minced garlic"),
            ("orange rind", "orange"),
            ("grated lemon peel", "lemon"),
            ("pork rinds", "pork rinds"),
            ("parmesan rind", "parmesan rind"),
            ("any kind cream soup", "cream soup"),
            ("cream soup, any kind", "cream soup"),
            ("any type of pasta", "pasta"),
            ("any kind", "any kind"),
        ] {
            assert_eq!(
                query_of(&FillSource::new(name, Some(1.0), Some("cup"))),
                query,
                "{name}"
            );
        }
    }

    #[test]
    fn a_red_pepper_that_is_the_vegetable_is_a_bell_pepper() {
        let list = fill_list(&[
            FillSource::new("red pepper", Some(2.0), None),
            FillSource::new("red bell pepper", Some(1.0), None),
            FillSource::new("diced green peppers", Some(1.0), Some("cup")),
            FillSource::new("yellow pepper", Some(8.0), Some("oz")),
            FillSource::new("orange pepper (bell)", Some(1.0), Some("tbsp")),
            FillSource::new("red pepper", Some(1.0), Some("tsp")),
            FillSource::new("crushed red pepper", Some(30.0), Some("g")),
            FillSource::new("roasted red peppers", Some(12.0), Some("oz")),
            FillSource::new("cayenne pepper", Some(1.0), Some("tsp")),
        ]);
        let got: Vec<(&str, u32, Option<&str>)> = list
            .iter()
            .map(|l| (l.query.as_str(), l.count, l.needs.as_deref()))
            .collect();
        assert_eq!(
            got,
            vec![
                ("red bell pepper", 3, None),
                ("green bell peppers", 1, None),
                ("yellow bell pepper", 1, Some("8 oz")),
                ("orange bell pepper", 1, None),
                ("red pepper", 1, None),
                ("crushed red pepper", 1, Some("30 g")),
                ("roasted red peppers", 1, Some("12 oz")),
                ("cayenne pepper", 1, None),
            ]
        );
    }
}
