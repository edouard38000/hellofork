//! The week's Box: picked Recipes scaled to the Plan's people, merged by ingredient and unit, Pantry items
//! flagged. Ported from the earlier shopping tool `build_shopping_list` (scaling and combining) and `cart_fill.fill_line`
//! (count and `needs`), adapted to the contract: Pantry items stay in the Box as lines with `pantry: true`
//! instead of being dropped, and units are the contract's US units.
//!
//! Merging: lines are keyed by (normalised name, dimension). All masses of one ingredient add up, all volumes
//! add up, and each count unit (count, clove, can) adds up on its own; mass and volume are never converted into
//! each other. Neutral cooking oils ("Cooking oil", "Vegetable oil", "canola oil") are one ingredient. Every
//! amount reads through the unit ladder ([`kitchen_amount`]), as on the recipe page and in cook mode, so a
//! 4-serving "1¼ lb" is never "20 oz" here (1 lb + 8 oz -> 1½ lb; 7⅓ tbsp of oil -> ½ cup); metric stays metric,
//! pinches stay pinches and are not scaled, as on the recipe page. A use with no amount
//! (to taste) joins that ingredient's first line; with no amount anywhere the line is "to taste". Lines keep the
//! order in which ingredients first appear in the picks.
//!
//! Pantry: a line is a Pantry item when the Agent flagged any of its uses (`Ingredient.pantry`) or its name is a
//! Staple (built-in list plus the person's Pantry staples). The person's own move (`order.setPantry`) wins.
//! Water (any name whose Staple is water, "chicken broth or water" too) gets no line at all (ticket #114).
//!
//! Count and needs (Cart Fill rules, ADR-0006 in the earlier shopping tool): produce sold one by one (lemons, limes,
//! onions...) and cans go in as their number, rounded up; every other line goes in as 1, with `needs` saying the
//! amount to set by hand ("1½ lb", "24") unless one product covers it: a plain count of at most 1, a volume of
//! at most 1 cup, up to 12 cloves.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use super::names::{key, merge_key, named_options, normalise_name};
use super::search::product_name;
use super::staples::{is_water, staple_of, staple_set};
use super::units::{Dimension, dimension_of, factor, to_measure};
use crate::recipes::scale::kitchen_amount;
use crate::types::{BoxLine, Recipe, RecipeId, Unit, WeekBox, WeekId};

/// The person's marks on a week's Box: Pantry moves and checklist ticks, by line id. Kept apart from the Box
/// itself, which is recomputed from the picks each time.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoxMarks {
    /// Lines the person moved: `true` to the Pantry, `false` to the Order.
    #[serde(default)]
    pub pantry: BTreeMap<String, bool>,
    /// Lines ticked on the Box checklist.
    #[serde(default)]
    pub checked: BTreeSet<String>,
}

/// The canonical unit string of a contract unit (`None` for a plain count or to taste).
fn canonical(unit: Unit) -> Option<&'static str> {
    Some(match unit {
        Unit::G => "g",
        Unit::Oz => "oz",
        Unit::Lb => "lb",
        Unit::Ml => "ml",
        Unit::FlOz => "fl oz",
        Unit::Cup => "cup",
        Unit::Tbsp => "tbsp",
        Unit::Tsp => "tsp",
        Unit::Clove => "clove",
        Unit::Can => "can",
        Unit::Pinch => "pinch",
        Unit::Count | Unit::ToTaste => return None,
    })
}

fn contract_unit(unit: Option<&str>) -> Unit {
    match unit {
        Some("g") => Unit::G,
        Some("oz") => Unit::Oz,
        Some("lb") => Unit::Lb,
        Some("ml") => Unit::Ml,
        Some("fl oz") => Unit::FlOz,
        Some("cup") => Unit::Cup,
        Some("tbsp") => Unit::Tbsp,
        Some("tsp") => Unit::Tsp,
        Some("clove") => Unit::Clove,
        Some("can") => Unit::Can,
        Some("pinch") => Unit::Pinch,
        _ => Unit::Count,
    }
}

/// Where a use goes within an ingredient: its dimension, or its count unit.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Slot {
    Mass,
    Volume,
    Count(Option<&'static str>),
    /// No amount anywhere: to taste.
    ToTaste,
}

impl Slot {
    fn id(&self) -> &str {
        match self {
            Slot::Mass => "mass",
            Slot::Volume => "volume",
            Slot::Count(None) => "count",
            Slot::Count(Some(unit)) => unit,
            Slot::ToTaste => "to_taste",
        }
    }
}

#[derive(Debug)]
struct Line {
    key: String,
    slot: Slot,
    name: String,
    search: String,
    base_total: f64,
    units: Vec<Option<&'static str>>,
    recipe_ids: Vec<RecipeId>,
    pantry: bool,
}

impl Line {
    fn add_recipe(&mut self, id: &RecipeId) {
        if !self.recipe_ids.contains(id) {
            self.recipe_ids.push(id.clone());
        }
    }
}

/// "Boneless skinless chicken breasts" from "boneless skinless chicken breasts": the first letter up.
fn capitalised(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The Box for `people`, from the week's picked Recipes (in pick order), the person's Pantry staples and marks.
pub fn build_box(
    week: WeekId,
    people: u8,
    recipes: &[Recipe],
    staples: &[String],
    marks: &BoxMarks,
) -> WeekBox {
    let staples = staple_set(staples);
    let mut keys: Vec<String> = Vec::new();
    let mut lines: HashMap<String, Vec<Line>> = HashMap::new();
    let mut no_amount: HashMap<String, Vec<(RecipeId, bool)>> = HashMap::new();
    let mut shown: HashMap<String, (String, String)> = HashMap::new();

    for recipe in recipes {
        let draft = &recipe.draft;
        let scale = if draft.base_servings == 0 {
            1.0
        } else {
            f64::from(people) / f64::from(draft.base_servings)
        };
        for ing in &draft.ingredients {
            let staple = staple_of(&ing.name, &staples);
            // Water is never bought nor kept: no line at all, so it can't be moved to the Order either.
            if staple.as_ref().is_some_and(is_water) {
                continue;
            }
            let is_pantry = ing.pantry || staple.is_some();
            let (k, name) = match staple {
                Some(staple) => (merge_key(staple.key), staple.shown),
                None => {
                    let display = named_options(&ing.name).swap_remove(0);
                    (merge_key(key(&display)), display)
                }
            };
            if !shown.contains_key(&k) {
                keys.push(k.clone());
                // Named as first written: the Agent's words when they name one ingredient ("Boneless skinless
                // chicken breasts"), else the cleaned option ("Turkey gravy"). Searched as the product a store sells.
                let written = ing.name.trim();
                // ...and no trailing note the cleaning dropped ("Salt to taste", "Butter divided").
                let lower = written.to_lowercase().replace('-', " ");
                let last_word = lower.split_whitespace().last().unwrap_or_default();
                let plain = !written.contains(['(', ',', '/'])
                    && !lower.contains(" or ")
                    && named_options(written)[0].ends_with(last_word);
                let display = if plain && normalise_name(written) == k {
                    capitalised(written)
                } else {
                    capitalised(&name)
                };
                shown.insert(k.clone(), (display, product_name(&name)));
            }
            let amount = ing
                .amount
                .filter(|a| a.is_finite() && *a > 0.0 && ing.unit != Unit::ToTaste);
            let Some(amount) = amount else {
                no_amount
                    .entry(k.clone())
                    .or_default()
                    .push((recipe.id.clone(), is_pantry));
                continue;
            };
            let unit = canonical(ing.unit);
            let slot = match dimension_of(unit) {
                Dimension::Mass => Slot::Mass,
                Dimension::Volume => Slot::Volume,
                Dimension::Count => Slot::Count(unit),
            };
            let entries = lines.entry(k.clone()).or_default();
            let line = match entries.iter().position(|l| l.slot == slot) {
                Some(i) => &mut entries[i],
                None => {
                    let (name, search) = shown[&k].clone();
                    entries.push(Line {
                        key: k.clone(),
                        slot,
                        name,
                        search,
                        base_total: 0.0,
                        units: Vec::new(),
                        recipe_ids: Vec::new(),
                        pantry: false,
                    });
                    entries.last_mut().expect("just pushed")
                }
            };
            // A pinch is a pinch for any number of people, as on the recipe page.
            let scale = if ing.unit == Unit::Pinch { 1.0 } else { scale };
            line.base_total += amount * scale * factor(unit);
            line.units.push(unit);
            line.add_recipe(&recipe.id);
            line.pantry |= is_pantry;
        }
    }

    let mut out = Vec::new();
    for k in keys {
        let mut entries = lines.remove(&k).unwrap_or_default();
        if let Some(uses) = no_amount.remove(&k) {
            if entries.is_empty() {
                let (name, search) = shown[&k].clone();
                entries.push(Line {
                    key: k.clone(),
                    slot: Slot::ToTaste,
                    name,
                    search,
                    base_total: 0.0,
                    units: Vec::new(),
                    recipe_ids: Vec::new(),
                    pantry: false,
                });
            }
            let target = &mut entries[0];
            for (id, pantry) in uses {
                target.add_recipe(&id);
                target.pantry |= pantry;
            }
        }
        out.extend(entries.into_iter().map(|line| finish(line, marks)));
    }

    // Ticket #107: whole packages of the lines bought, per serving of the picked Recipes.
    let price_estimate = crate::prices::box_estimate(&out, people, recipes.len());
    WeekBox {
        week,
        people,
        recipe_ids: recipes.iter().map(|r| r.id.clone()).collect(),
        lines: out,
        price_estimate,
    }
}

fn finish(line: Line, marks: &BoxMarks) -> BoxLine {
    let id = format!("{}|{}", line.key, line.slot.id());
    let (amount, unit) = match &line.slot {
        Slot::ToTaste => (None, Unit::ToTaste),
        Slot::Count(unit) => {
            let (amount, unit) = kitchen_amount(line.base_total, contract_unit(*unit));
            (Some(amount), unit)
        }
        Slot::Mass | Slot::Volume => {
            let unit = ladder_start(&line.slot, &line.units);
            let (amount, unit) = kitchen_amount(line.base_total / factor(canonical(unit)), unit);
            (Some(amount), unit)
        }
    };
    let (count, needs) = count_and_needs(&line.key, amount, unit);
    let (pantry, pantry_set_by_you) = match marks.pantry.get(&id) {
        Some(moved) => (*moved, true),
        None => (line.pantry, false),
    };
    let price_usd = crate::prices::line_cost(&line.name, amount, unit).map(crate::prices::cents);
    BoxLine {
        checked: marks.checked.contains(&id),
        id,
        icon: crate::pictures::icon(&line.name).to_string(),
        name: line.name,
        amount,
        unit,
        recipe_ids: line.recipe_ids,
        pantry,
        pantry_set_by_you,
        search_phrase: line.search,
        count,
        needs,
        price_usd,
    }
}

/// The unit a merged mass or volume enters the ladder in: grams or millilitres when every use is metric,
/// pinches when every use is a pinch, else ounces or teaspoons (the bottom of the US ladder).
fn ladder_start(slot: &Slot, units: &[Option<&'static str>]) -> Unit {
    let all = |u: &str| units.iter().all(|x| *x == Some(u));
    match slot {
        Slot::Mass if all("g") => Unit::G,
        Slot::Mass => Unit::Oz,
        _ if all("ml") => Unit::Ml,
        _ if all("pinch") => Unit::Pinch,
        _ => Unit::Tsp,
    }
}

/// Produce a store sells one by one, loose, so a plain count of it is a number of products (whole names, as
/// `names::normalise_name` writes them). Beyond the earlier shopping tool's list: potatoes, tomatoes, shallots, jalapeños.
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
    "sweet potato",
    "potato",
    "tomato",
    "shallot",
    "jalapeno",
];

/// The most of a part unit (cloves) one product covers: a head of garlic.
const PARTS_ONE_COVERS: f64 = 12.0;

fn is_piece_produce(key: &str) -> bool {
    let key = key
        .strip_prefix("fresh ")
        .or_else(|| key.strip_prefix("ripe "))
        .unwrap_or(key);
    PIECE_PRODUCE.contains(&key)
}

/// How many of the product to add, and the amount to check by hand when one product isn't the whole need.
fn count_and_needs(key: &str, amount: Option<f64>, unit: Unit) -> (u32, Option<String>) {
    let Some(amount) = amount else {
        return (1, None);
    };
    let whole = (amount - 1e-9).ceil().max(1.0) as u32;
    match unit {
        Unit::Count if is_piece_produce(key) => (whole, None),
        Unit::Can => (whole, None),
        Unit::Count if amount <= 1.0 + 1e-9 => (1, None),
        Unit::Clove if amount <= PARTS_ONE_COVERS + 1e-9 => (1, None),
        Unit::Ml | Unit::FlOz | Unit::Cup | Unit::Tbsp | Unit::Tsp | Unit::Pinch
            if to_measure(amount, canonical(unit)).quantity
                <= to_measure(1.0, Some("cup")).quantity + 1e-9 =>
        {
            (1, None)
        }
        _ => (1, Some(amount_label(amount, unit))),
    }
}

/// "1½ lb", "24", "2 cups", "¼ oz", "14 cloves": what the Recipes need, for the person to set on Instacart,
/// and an amount in a scaled cook step. Kitchen fractions read as the ingredient list writes them.
pub fn amount_label(amount: f64, unit: Unit) -> String {
    let n = kitchen_number(amount);
    let plural = amount > 1.0 + 1e-9;
    let label = match unit {
        Unit::Count => return n,
        Unit::ToTaste => return "to taste".into(),
        Unit::G => "g",
        Unit::Oz => "oz",
        Unit::Lb => "lb",
        Unit::Ml => "ml",
        Unit::FlOz => "fl oz",
        Unit::Tbsp => "tbsp",
        Unit::Tsp => "tsp",
        Unit::Cup if plural => "cups",
        Unit::Cup => "cup",
        Unit::Clove if plural => "cloves",
        Unit::Clove => "clove",
        Unit::Can if plural => "cans",
        Unit::Can => "can",
        Unit::Pinch if plural => "pinches",
        Unit::Pinch => "pinch",
    };
    format!("{n} {label}")
}

/// The kitchen fractions a label writes as one glyph, by hundredths: the front end's `num` (`src/lib/format.ts`).
const GLYPHS: [(i64, &str); 5] = [(25, "¼"), (33, "⅓"), (50, "½"), (67, "⅔"), (75, "¾")];

/// 1.5 → "1½", 0.25 → "¼", 0.6667 → "⅔", 12 → "12", 2.4 → "2.4", 0.12 → "0.12": the same as `num` in
/// `src/lib/format.ts`, so an amount reads the same on every screen.
pub fn kitchen_number(v: f64) -> String {
    let hundredths = (v * 100.0).round() as i64;
    let (whole, frac) = (hundredths.div_euclid(100), hundredths.rem_euclid(100));
    if let Some((_, glyph)) = GLYPHS.iter().find(|(h, _)| *h == frac) {
        return if whole == 0 {
            (*glyph).to_string()
        } else {
            format!("{whole}{glyph}")
        };
    }
    let text = format!("{:.2}", hundredths as f64 / 100.0);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_merged_amount_enters_the_ladder_at_its_bottom() {
        let start = |slot, units: &[Option<&'static str>]| ladder_start(&slot, units);
        assert_eq!(start(Slot::Mass, &[Some("lb"), Some("oz")]), Unit::Oz);
        assert_eq!(start(Slot::Mass, &[Some("g"), Some("g")]), Unit::G);
        assert_eq!(start(Slot::Mass, &[Some("g"), Some("oz")]), Unit::Oz);
        assert_eq!(start(Slot::Volume, &[Some("cup"), Some("tbsp")]), Unit::Tsp);
        assert_eq!(start(Slot::Volume, &[Some("ml")]), Unit::Ml);
        assert_eq!(start(Slot::Volume, &[Some("pinch")]), Unit::Pinch);
        assert_eq!(
            start(Slot::Volume, &[Some("pinch"), Some("tsp")]),
            Unit::Tsp
        );
    }

    #[test]
    fn needs_read_through_the_ladder_too() {
        assert_eq!(
            count_and_needs("chicken breast", Some(1.25), Unit::Lb),
            (1, Some("1¼ lb".into()))
        );
        assert_eq!(
            count_and_needs("vegetable oil", Some(0.5), Unit::Cup),
            (1, None)
        );
    }
}
