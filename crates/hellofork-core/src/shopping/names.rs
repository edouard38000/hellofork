//! Ingredient names, ported from the earlier shopping tool `src/shopping_list.py` (Names, Options), English only (the
//! French "ou" option and French word lists are dropped).
//!
//! `clean_name`: lowercase, the first option the name offers ("butter or 3 tablespoons margarine" -> "butter"),
//! no parentheticals or comma notes ("garlic, minced" -> "garlic"), hyphens as spaces, without "freshly",
//! "boneless", "skinless", a leading size word, trailing notes ("to taste", "divided"...) and adverb +
//! preparation pairs ("finely chopped"). `normalise_name` = `clean_name` with accents folded and the last word
//! singular: the key Box lines merge by, with every neutral cooking oil as one ([`merge_key`]).
//!
//! Options: "X or Y", "X/Y", "X and/or Y", "X (or Y)", "X, or Y" are named after the first. An option that only
//! describes takes its ingredient from another ("red or green bell pepper" -> "red bell pepper"), and a first
//! option naming only a variety takes the kind the last ends with ("red wine or balsamic vinegar" -> "red wine
//! vinegar"), unless the options carry their own amounts or the first names a whole food.

use std::sync::LazyLock;

use fancy_regex::Regex;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use super::staples::is_default_staple;
use super::units::{
    COUNT_UNITS, Dimension, UNICODE_FRACTIONS, canonical_unit, dimension_of, re, split_amount,
};

const SINGULAR_EXCEPTIONS: &[&str] = &[
    "asparagus",
    "hummus",
    "couscous",
    "molasses",
    "citrus",
    "swiss",
    "grits",
    "series",
    "species",
    "octopus",
    "brussels",
    "schnapps",
    "jus",
    "mayonnaise",
];

/// Singularise the last word of a phrase with simple English rules.
pub fn singularise(phrase: &str) -> String {
    let (head, last) = match phrase.rfind(' ') {
        Some(i) => (&phrase[..i], &phrase[i + 1..]),
        None => ("", phrase),
    };
    let single: String = if last.chars().count() <= 3 || SINGULAR_EXCEPTIONS.contains(&last) {
        last.into()
    } else if let Some(irregular) = match last {
        "leaves" => Some("leaf"),
        "loaves" => Some("loaf"),
        "halves" => Some("half"),
        "knives" => Some("knife"),
        _ => None,
    } {
        irregular.into()
    } else if let Some(stem) = last.strip_suffix("ies") {
        format!("{stem}y")
    } else if ["oes", "ches", "shes", "sses", "xes", "zzes"]
        .iter()
        .any(|s| last.ends_with(s))
    {
        last[..last.len() - 2].into()
    } else if last.ends_with('s') && !["ss", "us", "is"].iter().any(|s| last.ends_with(s)) {
        last[..last.len() - 1].into()
    } else {
        last.into()
    };
    if head.is_empty() {
        single
    } else {
        format!("{head} {single}")
    }
}

/// Text for comparing, never for showing: lowercase and without accents ("Crème Fraîche" -> "creme fraiche",
/// "jalapeño" -> "jalapeno"). Decomposes with NFKD and drops the combining marks.
pub fn fold_accents(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for c in text.to_lowercase().chars() {
        match c {
            'œ' => folded.push_str("oe"),
            'æ' => folded.push_str("ae"),
            'ø' => folded.push('o'),
            'ł' => folded.push('l'),
            'đ' | 'ð' => folded.push('d'),
            'þ' => folded.push_str("th"),
            'ß' => folded.push_str("ss"),
            other => folded.push(other),
        }
    }
    folded.nfkd().filter(|c| !is_combining_mark(*c)).collect()
}

/// The key an ingredient is merged by, and Staples are written in: [`clean_name`] with accents folded and the
/// last word singular, so "Tomatoes" and "tomato" are one ingredient.
pub fn normalise_name(name: &str) -> String {
    key(&clean_name(name))
}

pub(crate) fn key(shown: &str) -> String {
    singularise(&fold_accents(shown))
}

/// Neutral cooking oils, as keys: a cook uses any of them for the same job, so the Box buys one.
const NEUTRAL_OILS: &[&str] = &[
    "oil",
    "cooking oil",
    "vegetable oil",
    "canola oil",
    "neutral oil",
    "sunflower oil",
    "grapeseed oil",
    "corn oil",
    "safflower oil",
];

/// The key a Box line merges by: an ingredient's key, with every neutral cooking oil ("Cooking oil",
/// "Vegetable oil", "canola oil") as one. Oils with a taste of their own (olive, sesame, peanut) stay apart.
pub(crate) fn merge_key(key: String) -> String {
    if NEUTRAL_OILS.contains(&key.as_str()) {
        "cooking oil".into()
    } else {
        key
    }
}

/// The name a Box line shows and Instacart is searched for: the first option the name offers, cleaned, not
/// singularised ("black beans").
pub fn clean_name(name: &str) -> String {
    named_options(name).swap_remove(0)
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

static TRAILING_NOTES_RE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?:(?:^|\s+)(?:or\s+)?(?:to taste|for garnish|for serving|optional|divided|as needed|for (?:deep )?frying|for greasing|for dusting|for brushing|for drizzling))+$",
    )
});
static PREP_PHRASE_RE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(?:(?:finely|roughly|coarsely|thinly|thickly)\s+(?:chopped|diced|minced|sliced|grated|shredded|cut)|freshly\s+squeezed)\b",
    )
});
const DROP_WORDS: &[&str] = &["freshly", "boneless", "skinless"];
const LEADING_SIZES: &[&str] = &["extra large ", "jumbo ", "large ", "medium ", "small "];

fn replace_all(re: &Regex, text: &str, with: &str) -> String {
    re.replace_all(text, with).into_owned()
}

/// One option of a name, lowercase and already without parentheses and comma notes, as shown.
pub(crate) fn clean(text: &str) -> String {
    // Letters and digits stay ("2% milk" too), and so do the accents NFC couldn't attach to their letter.
    let kept: String = text
        .replace('-', " ")
        .chars()
        .map(|c| {
            let keep = (c.is_alphanumeric()
                || matches!(c, '&' | '\'' | ' ' | '%')
                || ('\u{300}'..='\u{36f}').contains(&c))
                && c != '_';
            if keep { c } else { ' ' }
        })
        .collect();
    // Each removal can uncover another one ("cheese for garnish thinly sliced": the note is only trailing once
    // the pair has gone), so they repeat until nothing changes, and cleaning a cleaned name changes nothing.
    let mut text = collapse(&kept);
    loop {
        let stripped = strip_once(&text);
        if stripped == text {
            return text;
        }
        text = stripped;
    }
}

/// One round of [`clean`]'s removals: trailing notes, adverb + preparation pairs, drop words, a leading size.
fn strip_once(text: &str) -> String {
    let text = replace_all(&TRAILING_NOTES_RE, text, "");
    let text = replace_all(&PREP_PHRASE_RE, &text, " ");
    let mut text = text
        .split_whitespace()
        .filter(|w| !DROP_WORDS.contains(w))
        .collect::<Vec<_>>()
        .join(" ");
    for size in LEADING_SIZES {
        if let Some(rest) = text.strip_prefix(size) {
            text = rest.to_string();
            break;
        }
    }
    text.trim().to_string()
}

// --- Options: "butter or margarine" -------------------------------------------

static OR_BREAK_RE: LazyLock<Regex> = LazyLock::new(|| re(r"\s+or\s+"));
/// A slash between letters ("butter/margarine"), never the one in "1/2".
static SLASH_BREAK_RE: LazyLock<Regex> = LazyLock::new(|| re(r"(?<=[^\W\d_])\s*/\s*(?=[^\W\d_])"));
static PARENTHESES_RE: LazyLock<Regex> = LazyLock::new(|| re(r"\(([^)]*)\)"));
/// Parentheses that offer another option, "(or margarine)", rather than a note, "(jarred or homemade)".
static NOTED_OPTION_RE: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?s)^\s*or\s+(?:use\s+)?(.*?)\s*$"));
static COMMA_OPTION_RE: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*or\s+([^,]*)"));
/// Words opening a name that offer nothing: "either butter or margarine", "or more chicken broth".
static NO_OPTION_RE: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\s*(?:either|or\s+(?:more|less|so)(?:\s+of)?)\b"));
static OR_WORD_RE: LazyLock<Regex> = LazyLock::new(|| re(r"\bor\b"));
static LEADING_OR_RE: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*or\b"));
/// An option opening with its own amount ("3 tablespoons margarine"), not with a kind ("2% milk").
static AMOUNT_START_RE: LazyLock<Regex> = LazyLock::new(|| {
    let fractions: String = UNICODE_FRACTIONS.iter().map(|(c, _)| *c).collect();
    re(&format!(r"^(?![\d.]+\s*%)[\d{fractions}]"))
});
/// A word that describes like "skim" does: the "2%" of "2% milk".
static PERCENT_RE: LazyLock<Regex> = LazyLock::new(|| re(r"^\d+(?:[.,]\d+)?%$"));
static AND_OR_RE: LazyLock<Regex> = LazyLock::new(|| re(r"\band\s*/\s*or\b"));
static WITHOUT_RE: LazyLock<Regex> = LazyLock::new(|| re(r"\bw/o\b"));
static WITH_RE: LazyLock<Regex> = LazyLock::new(|| re(r"\bw/"));
static OF_RE: LazyLock<Regex> = LazyLock::new(|| re(r"^of\s+"));

/// Words that describe an ingredient without naming one. An option made only of them takes its ingredient from
/// another option: "red or green bell pepper" offers "red bell pepper".
const DESCRIBING_WORDS: &[&str] = &[
    "red",
    "green",
    "yellow",
    "white",
    "brown",
    "black",
    "purple",
    "golden",
    "dark",
    "light",
    "fresh",
    "frozen",
    "canned",
    "dried",
    "dry",
    "jarred",
    "bottled",
    "homemade",
    "refrigerated",
    "instant",
    "hot",
    "warm",
    "lukewarm",
    "cold",
    "chilled",
    "iced",
    "boiling",
    "melted",
    "softened",
    "thawed",
    "cooked",
    "uncooked",
    "raw",
    "smoked",
    "toasted",
    "roasted",
    "grilled",
    "chopped",
    "minced",
    "diced",
    "sliced",
    "grated",
    "shredded",
    "crushed",
    "ground",
    "cubed",
    "cut",
    "torn",
    "pressed",
    "mashed",
    "beaten",
    "peeled",
    "seeded",
    "pitted",
    "packed",
    "rinsed",
    "drained",
    "whole",
    "halved",
    "small",
    "large",
    "jumbo",
    "salted",
    "unsalted",
    "sweetened",
    "unsweetened",
    "plain",
    "flavored",
    "seasoned",
    "unseasoned",
    "regular",
    "skim",
    "lowfat",
    "nonfat",
    "lite",
    "organic",
    "natural",
    "mild",
    "medium",
    "spicy",
    "sweet",
    "sharp",
    "baby",
    "extra",
    "virgin",
    "firm",
    "soft",
    "silken",
    "chunky",
    "smooth",
    "creamy",
    "crunchy",
    "curly",
    "italian",
    "mexican",
    "greek",
];
const DESCRIBING_PAIRS: &[&str] = &[
    "whole wheat",
    "whole grain",
    "low sodium",
    "reduced sodium",
    "low fat",
    "reduced fat",
    "fat free",
    "non fat",
    "sugar free",
    "gluten free",
    "extra virgin",
    "extra firm",
    "extra sharp",
    "flat leaf",
    "monterey jack",
    "pepper jack",
    "great northern",
    "yukon gold",
];
/// Foods that also say what another ingredient is made of: "olive or vegetable oil", "chicken or vegetable
/// broth", "corn or flour tortillas".
pub(crate) const FOOD_WORDS: &[&str] = &[
    "chicken",
    "beef",
    "vegetable",
    "veggie",
    "turkey",
    "pork",
    "fish",
    "mushroom",
    "olive",
    "canola",
    "peanut",
    "corn",
    "sesame",
    "coconut",
    "avocado",
    "sunflower",
    "safflower",
    "grapeseed",
    "lemon",
    "lime",
    "orange",
    "apple",
    "cranberry",
    "pineapple",
    "grape",
    "cherry",
    "flour",
    "wheat",
    "rice",
    "almond",
    "soy",
    "oat",
    "milk",
    "cider",
    "cheddar",
    "swiss",
    "jack",
    "mozzarella",
    "provolone",
    "parmesan",
    "romano",
    "colby",
    "feta",
    "pinto",
    "kidney",
    "navy",
    "cannellini",
    "jasmine",
    "basmati",
    "tomato",
    "marinara",
    "spaghetti",
    "pasta",
    "pizza",
    "teriyaki",
    "barbecue",
    "bbq",
];
/// Kinds of food a last option can name for a first option that only names its variety.
const KIND_NOUNS: &[&str] = &[
    "vinegar", "bean", "potato", "pepper", "broth", "stock", "oil", "cheese", "sauce", "flour",
    "sugar", "tortilla", "rice", "pasta", "noodle", "onion", "lettuce", "squash", "mushroom",
    "wine", "juice", "milk", "cream", "yogurt", "bread", "roll", "bun", "cracker", "chip",
    "lentil", "pea", "green", "apple", "tomato",
];
/// First options that name a whole food of their own, so the kind never joins them.
const WHOLE_FOODS: &[&str] = &[
    "sherry",
    "beer",
    "ale",
    "brandy",
    "bourbon",
    "rum",
    "vodka",
    "vermouth",
    "marsala",
    "sake",
    "mirin",
    "whiskey",
    "whisky",
    "cognac",
    "champagne",
    "cider",
    "coffee",
    "tea",
    "chicken",
    "beef",
    "pork",
    "turkey",
    "lamb",
    "fish",
    "salmon",
    "tuna",
    "shrimp",
    "tofu",
    "tempeh",
    "bacon",
    "ham",
    "sausage",
    "egg",
    "quinoa",
    "couscous",
    "barley",
    "bulgur",
    "farro",
    "orzo",
    "polenta",
    "grits",
    "corn",
    "spinach",
    "kale",
    "arugula",
    "cabbage",
    "chard",
    "broccoli",
    "cauliflower",
    "asparagus",
    "zucchini",
    "eggplant",
    "avocado",
    "edamame",
    "shallot",
    "scallion",
    "leek",
    "garlic",
    "pear",
    "ghee",
    "lard",
    "shortening",
    "buttermilk",
    "kefir",
    "half",
    "honey",
    "agave",
    "molasses",
    "syrup",
    "ketchup",
    "salsa",
    "mayonnaise",
    "mayo",
    "mustard",
    "relish",
    "pesto",
];
const KIND_VARIETIES: &[(&str, &str)] = &[
    ("wine", "vinegar"),
    ("cider", "vinegar"),
    ("sherry", "vinegar"),
    ("champagne", "vinegar"),
    ("rice", "vinegar"),
    ("rice", "wine"),
    ("apple", "juice"),
    ("potato", "chip"),
    ("tortilla", "chip"),
];

/// The options a name offers, or the name lowercased when cleaning leaves nothing of it.
pub(crate) fn named_options(name: &str) -> Vec<String> {
    let options = options(name);
    if options.is_empty() {
        vec![collapse(&name.to_lowercase())]
    } else {
        options
    }
}

fn split_re(re: &Regex, text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut last = 0;
    for m in re.find_iter(text).flatten() {
        parts.push(text[last..m.start()].to_string());
        last = m.end();
    }
    parts.push(text[last..].to_string());
    parts
}

fn is_match(re: &Regex, text: &str) -> bool {
    re.is_match(text).unwrap_or(false)
}

/// The options an ingredient name offers, cleaned for showing, in the order written: "Turkey gravy (jarred or
/// homemade) or 1 1/2-2 cups chicken gravy" -> ["turkey gravy", "chicken gravy"].
fn options(name: &str) -> Vec<String> {
    let text: String = name
        .nfc()
        .collect::<String>()
        .to_lowercase()
        .replace('’', "'");
    let text = replace_all(&AND_OR_RE, &text, " or ");
    let text = replace_all(&WITHOUT_RE, &text, " without ");
    let text = replace_all(&WITH_RE, &text, " with ");

    let mut noted: Vec<String> = Vec::new();
    let mut without_parentheses = String::with_capacity(text.len());
    let mut last = 0;
    for c in PARENTHESES_RE.captures_iter(&text).flatten() {
        let whole = c.get(0).expect("group 0");
        without_parentheses.push_str(&text[last..whole.start()]);
        without_parentheses.push(' ');
        last = whole.end();
        if let Ok(Some(option)) = NOTED_OPTION_RE.captures(&c[1]) {
            noted.push(option[1].to_string());
        }
    }
    without_parentheses.push_str(&text[last..]);

    let (mut first, notes) = match without_parentheses.split_once(',') {
        Some((first, notes)) => (first.to_string(), notes.to_string()),
        None => (without_parentheses, String::new()),
    };
    if let Ok(Some(option)) = COMMA_OPTION_RE.captures(&notes) {
        // "chicken broth, or water"
        noted.insert(0, option[1].to_string());
    } else if only_describes(&words(&clean(&first))) {
        // "red, green or yellow bell pepper"
        let segments: Vec<&str> = notes.split(',').collect();
        if let Some(last) = segments.iter().position(|s| is_match(&OR_WORD_RE, s)) {
            let mut joined = vec![first.clone()];
            joined.extend(
                segments[..=last]
                    .iter()
                    .map(|s| replace_all(&LEADING_OR_RE, s, "")),
            );
            first = joined.join(" or ");
        }
    }
    let opened = format!(" {}", replace_all(&NO_OPTION_RE, &first, ""));
    let mut parts = split_re(&OR_BREAK_RE, &opened);
    parts.extend(noted);
    let parts: Vec<String> = parts.iter().flat_map(|p| slashed(p)).collect();

    let mut options = Vec::new();
    let mut own_amounts = false;
    for (i, part) in parts.into_iter().enumerate() {
        let part = if i > 0 {
            // The line's amount is the first option's: another option's own amount goes.
            let (part, had_amount) = without_amount(&part);
            own_amounts |= had_amount;
            part
        } else {
            part
        };
        let option = clean(&part);
        if !option.is_empty() {
            options.push(option);
        }
    }
    if options.len() > 1 {
        share_ingredient(options, own_amounts)
    } else {
        options
    }
}

/// A part of a name split at its slashes ("butter/margarine", "lemon/lime juice"), except after a lone word that
/// is neither a describing word nor a food, which a slash rather joins to the name that follows ("chili/garlic
/// sauce", "Cajun/Creole seasoning").
fn slashed(part: &str) -> Vec<String> {
    let pieces = split_re(&SLASH_BREAK_RE, part);
    let mut split = vec![pieces[0].clone()];
    for piece in &pieces[1..] {
        let before = words(&clean(split.last().expect("non-empty")));
        let lone_name = before.len() == 1
            && !describing(&before[0])
            && !FOOD_WORDS.contains(&before[0].as_str());
        if lone_name && piece.split_whitespace().count() > 1 {
            let last = split.last_mut().expect("non-empty");
            *last = format!("{last} {piece}");
        } else {
            split.push(piece.clone());
        }
    }
    split
}

/// Another option without its own amount, and whether it had one: "3 tablespoons margarine" -> "margarine".
fn without_amount(option: &str) -> (String, bool) {
    let option = option.trim();
    let (value, rest) = if is_match(&AMOUNT_START_RE, option) {
        split_amount(option)
    } else {
        (None, option.to_string())
    };
    if value.is_none() {
        return (option.to_string(), false);
    }
    let mut words: Vec<&str> = rest.split_whitespace().collect();
    for count in [2, 1] {
        let unit = if words.len() > count {
            canonical_unit(Some(&words[..count].join(" ")))
        } else {
            None
        };
        if let Some(unit) = unit
            && (dimension_of(Some(&unit)) != Dimension::Count
                || COUNT_UNITS.contains(&unit.as_str()))
        {
            words.drain(..count);
            break;
        }
    }
    (replace_all(&OF_RE, &words.join(" "), ""), true)
}

/// An option's words, folded for comparing, one per word shown.
pub(crate) fn words(option: &str) -> Vec<String> {
    option.split_whitespace().map(fold_accents).collect()
}

fn describing(word: &str) -> bool {
    DESCRIBING_WORDS.contains(&word) || is_match(&PERCENT_RE, word)
}

/// Whether an option's words only describe an ingredient: "red", "chopped fresh", "low sodium", "1%".
fn only_describes(words: &[String]) -> bool {
    !words.is_empty()
        && (DESCRIBING_PAIRS.contains(&words.join(" ").as_str())
            || words.iter().all(|w| describing(w)))
}

/// How many leading words describe the ingredient the others name: 1 in "green bell pepper", 2 in "whole wheat
/// flour", 0 in "tomatoes".
fn describing_length(words: &[String]) -> usize {
    if words.len() > 2 && DESCRIBING_PAIRS.contains(&words[..2].join(" ").as_str()) {
        return 2;
    }
    if words.len() > 1 && (describing(&words[0]) || FOOD_WORDS.contains(&words[0].as_str())) {
        return 1;
    }
    0
}

/// Whether an option names an ingredient by what it's made of: "vegetable oil", "monterey jack cheese".
fn opens_with_food(words: &[String]) -> bool {
    words.len() > 1
        && (FOOD_WORDS.contains(&words[0].as_str())
            || DESCRIBING_PAIRS.contains(&words[..2].join(" ").as_str()))
}

/// Options that only describe an ingredient take it from the nearest option naming one, a later one first; so
/// does a lone food before an option opening with another, unless the options have their own amounts. When no
/// option names an ingredient ("fresh or frozen"), the name is a single option.
fn share_ingredient(options: Vec<String>, own_amounts: bool) -> Vec<String> {
    let words: Vec<Vec<String>> = options.iter().map(|o| words(o)).collect();
    let mut describes: Vec<bool> = words.iter().map(|w| only_describes(w)).collect();
    for i in 0..words.len() {
        let w = &words[i];
        if !describes[i] && !own_amounts && w.len() == 1 && FOOD_WORDS.contains(&w[0].as_str()) {
            let j = (i + 1..words.len()).find(|&j| !describes[j]);
            describes[i] = j.is_some_and(|j| opens_with_food(&words[j]));
        }
    }
    if describes.iter().all(|d| *d) {
        return vec![options.join(" or ")];
    }
    let mut shared = Vec::with_capacity(options.len());
    for (i, option) in options.iter().enumerate() {
        let mut option = option.clone();
        if describes[i] {
            let j = (i + 1..options.len())
                .chain((0..i).rev())
                .find(|&j| !describes[j])
                .expect("one option names an ingredient");
            let start = describing_length(&words[j]);
            let named = &words[j][start..];
            if !named.iter().any(|w| words[i].contains(w)) {
                // "milk or almond milk" stays "milk"
                let mut joined = vec![option.as_str()];
                joined.extend(options[j].split_whitespace().skip(start));
                option = clean(&joined.join(" "));
            }
        }
        shared.push(option);
    }
    if !describes[0] && !own_amounts {
        let last = shared.last().expect("non-empty").clone();
        shared[0] = with_kind(&shared[0], &last);
    }
    shared
}

/// The first option with the kind of food the last one ends with, when the first only names a variety of it:
/// ("red wine", "balsamic vinegar") -> "red wine vinegar", ("pinto", "black beans") -> "pinto beans".
fn with_kind(first: &str, last: &str) -> String {
    let Some(kind_shown) = last.split_whitespace().last() else {
        return first.into();
    };
    let kind = singularise(&fold_accents(kind_shown));
    let Some(end) = words(first).pop() else {
        return first.into();
    };
    let single = singularise(&end);
    if last.split_whitespace().count() < 2 || !KIND_NOUNS.contains(&kind.as_str()) || single == kind
    {
        return first.into();
    }
    if single != end || is_default_staple(first) {
        // a plural or a Staple names a whole food
        return first.into();
    }
    if (KIND_NOUNS.contains(&single.as_str()) || WHOLE_FOODS.contains(&single.as_str()))
        && !KIND_VARIETIES.contains(&(single.as_str(), kind.as_str()))
    {
        return first.into();
    }
    format!("{first} {kind_shown}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_cooking_oils_merge_and_tasty_oils_stay_apart() {
        for name in [
            "Cooking oil",
            "Vegetable oil",
            "canola oil",
            "oil",
            "Sunflower Oil",
        ] {
            assert_eq!(merge_key(normalise_name(name)), "cooking oil", "{name}");
        }
        for name in ["olive oil", "sesame oil", "peanut oil", "chili oil"] {
            assert_eq!(
                merge_key(normalise_name(name)),
                normalise_name(name),
                "{name}"
            );
        }
    }

    /// #10: a trailing note before a preparation pair goes too, so cleaning a cleaned name changes nothing.
    #[test]
    fn a_note_before_a_preparation_pair_goes() {
        let name = "GREEN FRESHLY CHEESE for garnish thinly sliced";
        assert_eq!(clean_name(name), "green cheese");
        assert_eq!(normalise_name(name), "green cheese");
        for name in [
            "Jalapeño for garnish freshly squeezed",
            "Tomatoes as needed finely chopped",
            "Chicken breasts divided thinly sliced",
        ] {
            let once = clean_name(name);
            assert_eq!(clean_name(&once), once, "{name}");
            assert_eq!(normalise_name(&normalise_name(name)), normalise_name(name));
        }
        assert_eq!(clean_name("Tomatoes as needed finely chopped"), "tomatoes");
    }
}
