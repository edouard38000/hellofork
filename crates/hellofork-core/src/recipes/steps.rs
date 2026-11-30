//! Amounts inside a Recipe's step text, scaled with its ingredient list.
//!
//! `recipe.v2.txt` asks the Agent to name ingredients in steps without their amounts ("half the butter"), but
//! Recipes written with v1, Video imports and an Agent that slips still carry some ("the remaining 0.5 tbsp
//! butter", "1¼ cups water"). Each amount followed by a kitchen unit is scaled by the same rules as the
//! ingredient list ([`super::scale_amount`], the unit ladder) and written the way the list and the Box show it,
//! with kitchen fractions ("1½ tsp", "2½ cups"). Everything else stays as written: times, temperatures, sizes ("½-inch cubes"),
//! plain counts ("2 scallions") and package sizes ("a 15 oz can", "(15 oz)").

use std::sync::LazyLock;

use fancy_regex::{Captures, Regex};

use super::scale_amount;
use crate::shopping::{amount_label, kitchen_number, parse_quantity};
use crate::types::Unit;

const GLYPHS: &str = "½⅓⅔¼¾⅛⅜⅝⅞";

/// "1-1/2", "1 1/2", "1½", "½", "1/2", "0.5", "2".
fn num() -> String {
    format!(r"(?:\d+-\d+/\d+|\d+\s+\d+/\d+|\d+\s*[{GLYPHS}]|[{GLYPHS}]|\d+/\d+|\d*\.\d+|\d+)")
}

const UNIT: &str = r"fl\.?\s*oz|fluid\s+ounces?|tablespoons?|tbsps?|tbs|teaspoons?|tsps?|cups?|ounces?|oz|pounds?|lbs?|grams?|g|millilit(?:er|re)s?|ml|cloves?|cans?";

/// An amount (or a range of two) right before a unit word. Not part of another number or word, not right after
/// an opening parenthesis ("(15 oz)"), not hyphenated onto the unit ("15-oz can"). A dash between two rising
/// numbers reads as a range ("1-2 tbsp"); prose like "step 1 - 2 cups" would too, which steps never write.
static AMOUNT_RE: LazyLock<Regex> = LazyLock::new(|| {
    let num = num();
    let pattern = format!(
        r"(?i)(?<![\w.,/({GLYPHS}-])(?P<low>{num})(?:\s*(?P<sep>-|–|to)\s*(?P<high>{num}))?[ \t]*(?P<unit>{UNIT})(?![\w-])"
    );
    Regex::new(&pattern).unwrap_or_else(|e| panic!("bad step amount regex: {e}"))
});

/// A package word after the amount: "a 15 oz can", "one 8 oz package" give a size to buy, not an amount to use.
static PACKAGE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s+(?:cans?|jars?|packages?|packs?|bags?|boxes|box|containers?|tins?|cartons?|bottles?|blocks?|tubs?)\b")
        .unwrap_or_else(|e| panic!("bad package regex: {e}"))
});

fn unit_of(word: &str) -> Option<Unit> {
    let w = word.to_lowercase();
    Some(if w.starts_with("fl") {
        Unit::FlOz
    } else if w.starts_with("tablespoon") || w.starts_with("tbs") {
        Unit::Tbsp
    } else if w.starts_with("teaspoon") || w.starts_with("tsp") {
        Unit::Tsp
    } else if w.starts_with("cup") {
        Unit::Cup
    } else if w.starts_with("ounce") || w == "oz" {
        Unit::Oz
    } else if w.starts_with("pound") || w.starts_with("lb") {
        Unit::Lb
    } else if w.starts_with("gram") || w == "g" {
        Unit::G
    } else if w.starts_with("millilit") || w == "ml" {
        Unit::Ml
    } else if w.starts_with("clove") {
        Unit::Clove
    } else if w.starts_with("can") {
        Unit::Can
    } else {
        return None;
    })
}

/// A step's text with every amount in it scaled by `factor` and written in kitchen fractions.
pub fn scale_step_text(text: &str, factor: f64) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for caps in AMOUNT_RE.captures_iter(text) {
        let Ok(caps) = caps else { break };
        let whole = caps.get(0).expect("group 0");
        let Some(replacement) = replacement(&caps, &text[whole.end()..], factor) else {
            continue;
        };
        out.push_str(&text[last..whole.start()]);
        out.push_str(&replacement);
        last = whole.end();
    }
    out.push_str(&text[last..]);
    out
}

fn replacement(caps: &Captures, after: &str, factor: f64) -> Option<String> {
    let unit = unit_of(caps.name("unit")?.as_str())?;
    if unit != Unit::Can && PACKAGE_RE.is_match(after).unwrap_or(false) {
        return None;
    }
    let low = caps.name("low")?;
    let low_amount = parse_quantity(low.as_str())?;
    let Some(high) = caps.name("high") else {
        let (amount, unit) = scale_amount(low_amount, unit, factor);
        return Some(amount_label(amount, unit));
    };
    let high_amount = parse_quantity(high.as_str())?;
    let (high_scaled, high_unit) = scale_amount(high_amount, unit, factor);
    let high_label = amount_label(high_scaled, high_unit);
    if low_amount > high_amount {
        // Not a range ("step 2 - 1 cup rice"): only the amount next to the unit is one.
        let start = caps.get(0)?.start();
        let before = &caps.get(0)?.as_str()[..high.start() - start];
        return Some(format!("{before}{high_label}"));
    }
    let (low_scaled, low_unit) = scale_amount(low_amount, unit, factor);
    Some(if low_unit == high_unit {
        format!("{} to {high_label}", kitchen_number(low_scaled))
    } else {
        format!("{} to {high_label}", amount_label(low_scaled, low_unit))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str, factor: f64) -> String {
        scale_step_text(text, factor)
    }

    #[test]
    fn amounts_scale_with_the_ingredient_list() {
        assert_eq!(
            at("Add the remaining 0.5 tbsp Butter and stir.", 2.0),
            "Add the remaining 1 tbsp Butter and stir."
        );
        assert_eq!(
            at("Combine the rice, 1¼ cups water and salt.", 2.0),
            "Combine the rice, 2½ cups water and salt."
        );
        // 2 tbsp x 2 lands on ¼ cup, as the ingredient list writes it.
        assert_eq!(at("Whisk in 2 tbsp water.", 2.0), "Whisk in ¼ cup water.");
        assert_eq!(at("Use 3 cloves garlic.", 1.5), "Use 5 cloves garlic.");
        assert_eq!(at("Add 1 1/2 teaspoons cumin.", 2.0), "Add 1 tbsp cumin.");
        assert_eq!(at("Add 12 oz chicken.", 2.0), "Add 1½ lb chicken.");
        assert_eq!(at("Add 1 can chickpeas.", 3.0), "Add 3 cans chickpeas.");
        // The US mixed number with a dash is one amount, not a range.
        assert_eq!(at("Add 1-1/2 cups broth.", 2.0), "Add 3 cups broth.");
    }

    #[test]
    fn decimals_become_kitchen_fractions_at_the_base_servings() {
        assert_eq!(
            at("Melt 0.5 tbsp butter, then 0.25 cup broth.", 1.0),
            "Melt 1½ tsp butter, then ¼ cup broth."
        );
        assert_eq!(at("Stir in 0.75 cup milk.", 1.0), "Stir in ¾ cup milk.");
    }

    #[test]
    fn a_step_reads_an_amount_as_the_ingredient_list_does() {
        // 10 oz for 2 is 20 oz for 4: past a pound, so "1¼ lb" in the list, the steps and the Box alike.
        assert_eq!(at("Add 10 oz chicken.", 2.0), "Add 1¼ lb chicken.");
        let (amount, unit) = scale_amount(10.0, Unit::Oz, 2.0);
        assert_eq!(amount_label(amount, unit), "1¼ lb");
        // 6 tbsp is past ¼ cup: cups, never "6 tbsp".
        assert_eq!(at("Drizzle 3 tbsp oil.", 2.0), "Drizzle ⅓ cup oil.");
    }

    #[test]
    fn ranges_scale_both_ends() {
        assert_eq!(at("Add 1-2 tbsp water.", 1.5), "Add 1½ to 3 tbsp water.");
        // The ends may land in different units.
        assert_eq!(at("Add 1-2 tbsp water.", 2.0), "Add 2 tbsp to ¼ cup water.");
        assert_eq!(at("Add 1 to 2 tbsp water.", 1.0), "Add 1 to 2 tbsp water.");
        assert_eq!(at("Step 2 - 1 cup rice.", 2.0), "Step 2 - 2 cups rice.");
    }

    #[test]
    fn times_temperatures_sizes_and_packages_stay() {
        let keep = [
            "Preheat the oven to 425°F. Roast until browned, 15 to 18 minutes.",
            "Dice the sweet potato into ½-inch cubes.",
            "Thinly slice 2 scallions.",
            "Open a 15 oz can of chickpeas.",
            "Drain one 15-oz can of beans.",
            "Add 1 can (15 oz) chickpeas.",
            "Use a 12-inch pan with 2 garlic cloves.",
            "Cook 1 minute more, then 30 seconds.",
            "Plan for week 2026-W49.",
        ];
        for text in keep {
            let want = if text == "Add 1 can (15 oz) chickpeas." {
                "Add 2 cans (15 oz) chickpeas.".to_string()
            } else {
                text.to_string()
            };
            assert_eq!(at(text, 2.0), want, "{text}");
        }
    }

    #[test]
    fn bold_ingredient_names_keep_their_markers() {
        assert_eq!(
            at("Add the remaining 0.5 tbsp **butter**.", 2.0),
            "Add the remaining 1 tbsp **butter**."
        );
    }
}
