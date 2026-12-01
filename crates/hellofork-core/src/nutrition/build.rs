//! Builds the bundled nutrition table (`data/usda-nutrition.tsv`) from USDA FoodData Central's CSV downloads:
//! `hellofork-dev usda-table <sr legacy dir> <foundation dir>` (see `data/USDA.md` for the versions and checksums).
//!
//! Only the foods [`super::names::NAMES`] points at are kept, each with the nine `Nutrition` nutrients per 100 g
//! and the gram weights of a cup, tablespoon, teaspoon, one item ("each"), a garlic clove and a can.
//!
//! - Energy is FDC nutrient 1008 (kcal), else Atwater specific (2048), else general (2047); sugar is 2000, else
//!   1063 (NLEA). The other ids: fat 1004, saturated fat 1258, carbohydrate 1005, fibre 1079, protein 1003,
//!   cholesterol 1253, sodium 1093.
//! - A value USDA leaves out stays blank (the core then uses the Agent's figure for that nutrient), except where
//!   it is zero by definition: no carbohydrate means no sugar and no fibre, no fat means no saturated fat, and a
//!   plant food (USDA food categories for spices, oils, fruit, vegetables, nuts, legumes and grains) has no
//!   cholesterol.
//! - Cup, tablespoon and teaspoon come from the food's own portions ("cup, chopped", "tbsp"), the first one
//!   listed; a missing one is worked out from another (1 cup = 16 tbsp = 48 tsp). "Each" is the portion
//!   [`HINTS`] names, else the "medium" one. A can is USDA's "can" portion ("can drained"), else [`HINTS`]'
//!   weight. A clove is the "clove" portion (garlic).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::Path;

use super::names::NAMES;

/// Per-food portion choices, by fdc_id: the "each" portion (a label prefix, as the table's `each_portion` column
/// shows it) and a can's net grams when USDA lists no "can" portion for the food.
pub struct Hint {
    pub fdc_id: u32,
    pub each: Option<&'static str>,
    pub can_g: Option<f64>,
}

const fn each(fdc_id: u32, label: &'static str) -> Hint {
    Hint {
        fdc_id,
        each: Some(label),
        can_g: None,
    }
}

const fn can(fdc_id: u32, grams: f64) -> Hint {
    Hint {
        fdc_id,
        each: None,
        can_g: Some(grams),
    }
}

/// See [`Hint`]. "Each" picks the size a US recipe means by "1 lemon" or "2 eggs" (large eggs, a 6½-inch pita).
/// Can weights where USDA has no can portion: black and cannellini beans count the whole 15 oz can (425 g),
/// because USDA's rows for them are canned solids and liquids (chickpeas, kidney and pinto beans use USDA's own
/// drained-can portions, 253, 266 and 277 g, with drained-solids rows); a 14.5 oz can of diced
/// tomatoes or broth is 411 g; a 28 oz can of crushed tomatoes is 794 g; a 13.5 fl oz can of coconut milk is
/// 400 g; an 8 oz can of tomato sauce is 227 g; a 6 oz can of tomato paste is 170 g.
pub const HINTS: &[Hint] = &[
    each(167746, "fruit (2-1/8"),         // lemon
    each(168155, "fruit (2\" dia)"),      // lime
    each(171705, "avocado"),              // avocado
    each(171287, "large"),                // egg
    each(168409, "cucumber"),             // cucumber
    each(168576, "pepper"),               // jalapeño
    each(170106, "pepper"),               // red chili
    each(169383, "pepper, large"),        // yellow bell pepper (USDA lists only the large one)
    each(169247, "head"),                 // romaine
    each(169986, "head medium"),          // cauliflower
    each(175036, "tortilla"),             // corn tortilla
    each(175037, "tortilla (approx 7-8"), // flour tortilla
    each(174915, "pita, large"),          // pita
    each(172796, "roll"),                 // burger bun
    each(175063, "muffin"),               // English muffin
    each(171845, "piece"),                // naan
    each(168558, "spear, small"),         // dill pickle
    each(174924, "slice"),                // bread
    each(170027, "potato medium"),        // russet potato
    each(169228, "eggplant, unpeeled"),   // eggplant
    each(168482, "sweetpotato"),          // sweet potato
    each(169910, "fruit without refuse"), // mango
    each(169097, "fruit"),                // orange
    each(168177, "fruit 2-1/4"),          // asian pear
    can(175188, 425.0),                   // black beans (solids and liquids)
    can(175204, 425.0),                   // cannellini beans (solids and liquids)
    can(170051, 411.0),                   // diced tomatoes
    can(170501, 794.0),                   // crushed tomatoes
    can(170173, 400.0),                   // coconut milk
    can(170054, 227.0),                   // tomato sauce
    can(170459, 170.0),                   // tomato paste
    can(174536, 411.0),                   // chicken broth
    can(171583, 411.0),                   // vegetable broth
    can(171538, 411.0),                   // beef broth
];

/// Foods whose USDA cup weight is for one shape only, so a cup of them stays unresolved: pasta's first cup portion
/// is spaghetti (91 g) and a cup of orzo or penne weighs something else.
pub const NO_VOLUME: &[u32] = &[169736];

const NUTRIENTS: [&[&str]; 9] = [
    &["1008", "2048", "2047"], // energy, kcal
    &["1004"],                 // fat
    &["1258"],                 // saturated fat
    &["1005"],                 // carbohydrate
    &["2000", "1063"],         // sugar
    &["1079"],                 // fibre
    &["1003"],                 // protein
    &["1253"],                 // cholesterol, mg
    &["1093"],                 // sodium, mg
];

/// USDA food categories with no cholesterol: spices and herbs, fats and oils (plant oils; butter is dairy and
/// lard reports its own), fruit, vegetables, nuts and seeds, legumes, cereal grains and pasta.
const PLANT_CATEGORIES: &[&str] = &["2", "4", "9", "11", "12", "16", "20"];

pub const HEADER: &str = "fdc_id\tdataset\tdescription\tenergy_kcal\tfat_g\tsaturated_fat_g\tcarbohydrate_g\t\
sugar_g\tdietary_fiber_g\tprotein_g\tcholesterol_mg\tsodium_mg\tcup_g\ttbsp_g\ttsp_g\teach_g\tclove_g\tcan_g\t\
each_portion";

struct Portion {
    label: String,
    grams_each: f64,
}

struct Food {
    dataset: &'static str,
    description: String,
    category: String,
    nutrients: HashMap<String, f64>,
    portions: Vec<Portion>,
}

fn reader(path: &Path) -> anyhow::Result<csv::Reader<std::fs::File>> {
    csv::Reader::from_path(path).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))
}

fn column(headers: &csv::StringRecord, name: &str) -> anyhow::Result<usize> {
    headers
        .iter()
        .position(|h| h == name)
        .ok_or_else(|| anyhow::anyhow!("no {name} column"))
}

/// Reads the foods `wanted` from one FDC download folder (`food.csv`, `food_nutrient.csv`, `food_portion.csv`,
/// `measure_unit.csv`), keeping only rows of `data_type`.
fn read_dataset(
    dir: &Path,
    data_type: &str,
    dataset: &'static str,
    wanted: &BTreeSet<u32>,
    out: &mut BTreeMap<u32, Food>,
) -> anyhow::Result<()> {
    let mut r = reader(&dir.join("food.csv"))?;
    let h = r.headers()?.clone();
    let (id, ty, desc, cat) = (
        column(&h, "fdc_id")?,
        column(&h, "data_type")?,
        column(&h, "description")?,
        column(&h, "food_category_id")?,
    );
    for rec in r.records() {
        let rec = rec?;
        let Ok(fdc) = rec[id].parse::<u32>() else {
            continue;
        };
        if rec[ty] == *data_type && wanted.contains(&fdc) {
            out.insert(
                fdc,
                Food {
                    dataset,
                    description: rec[desc].to_string(),
                    category: rec[cat].to_string(),
                    nutrients: HashMap::new(),
                    portions: Vec::new(),
                },
            );
        }
    }

    let mut r = reader(&dir.join("food_nutrient.csv"))?;
    let h = r.headers()?.clone();
    let (id, nid, amount) = (
        column(&h, "fdc_id")?,
        column(&h, "nutrient_id")?,
        column(&h, "amount")?,
    );
    for rec in r.records() {
        let rec = rec?;
        let Some(food) = rec[id].parse::<u32>().ok().and_then(|f| out.get_mut(&f)) else {
            continue;
        };
        if food.dataset != dataset {
            continue;
        }
        if let Ok(v) = rec[amount].parse::<f64>() {
            food.nutrients.insert(rec[nid].to_string(), v);
        }
    }

    let mut units = HashMap::new();
    let mut r = reader(&dir.join("measure_unit.csv"))?;
    for rec in r.records() {
        let rec = rec?;
        units.insert(rec[0].to_string(), rec[1].to_string());
    }

    let mut r = reader(&dir.join("food_portion.csv"))?;
    let h = r.headers()?.clone();
    let (id, amount, unit, modifier, description, grams) = (
        column(&h, "fdc_id")?,
        column(&h, "amount")?,
        column(&h, "measure_unit_id")?,
        column(&h, "modifier")?,
        column(&h, "portion_description")?,
        column(&h, "gram_weight")?,
    );
    for rec in r.records() {
        let rec = rec?;
        let Some(food) = rec[id].parse::<u32>().ok().and_then(|f| out.get_mut(&f)) else {
            continue;
        };
        if food.dataset != dataset {
            continue;
        }
        let (Ok(n), Ok(g)) = (rec[amount].parse::<f64>(), rec[grams].parse::<f64>()) else {
            continue;
        };
        if n <= 0.0 || g <= 0.0 {
            continue;
        }
        let unit = units.get(&rec[unit]).map(String::as_str).unwrap_or("");
        let text = if rec[modifier].is_empty() {
            &rec[description]
        } else {
            &rec[modifier]
        };
        let label = match unit {
            "" | "undetermined" | "RACC" => text.to_string(),
            u => format!("{u} {text}"),
        };
        food.portions.push(Portion {
            label: label.trim().to_lowercase(),
            grams_each: g / n,
        });
    }
    Ok(())
}

fn starts_with_word(label: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|p| {
        label.strip_prefix(p).is_some_and(|rest| {
            rest.is_empty() || !rest.starts_with(|c: char| c.is_ascii_alphabetic())
        })
    })
}

fn first(food: &Food, prefixes: &[&str]) -> Option<f64> {
    food.portions
        .iter()
        .find(|p| starts_with_word(&p.label, prefixes))
        .map(|p| p.grams_each)
}

fn num(v: Option<f64>) -> String {
    match v {
        Some(v) => {
            let s = format!("{:.3}", v);
            let s = s.trim_end_matches('0').trim_end_matches('.');
            s.to_string()
        }
        None => String::new(),
    }
}

/// The table's TSV text, from the SR Legacy and Foundation Foods download folders.
pub fn build(sr_dir: &Path, foundation_dir: &Path) -> anyhow::Result<String> {
    let wanted: BTreeSet<u32> = NAMES.iter().map(|(_, id)| *id).collect();
    let mut foods = BTreeMap::new();
    read_dataset(sr_dir, "sr_legacy_food", "sr_legacy", &wanted, &mut foods)?;
    read_dataset(
        foundation_dir,
        "foundation_food",
        "foundation",
        &wanted,
        &mut foods,
    )?;
    if let Some(missing) = wanted.iter().find(|id| !foods.contains_key(id)) {
        anyhow::bail!("fdc_id {missing} is in no download (or not SR Legacy / Foundation)");
    }
    let hints: HashMap<u32, &Hint> = HINTS.iter().map(|h| (h.fdc_id, h)).collect();
    if let Some(h) = HINTS.iter().find(|h| !wanted.contains(&h.fdc_id)) {
        anyhow::bail!("a hint names fdc_id {}, which NAMES doesn't use", h.fdc_id);
    }

    let mut out = String::from(HEADER);
    out.push('\n');
    for (fdc, food) in &foods {
        let mut v: Vec<Option<f64>> = NUTRIENTS
            .iter()
            .map(|ids| ids.iter().find_map(|id| food.nutrients.get(*id).copied()))
            .collect();
        if v[3] == Some(0.0) {
            v[4].get_or_insert(0.0);
            v[5].get_or_insert(0.0);
        }
        if v[1] == Some(0.0) {
            v[2].get_or_insert(0.0);
        }
        if PLANT_CATEGORIES.contains(&food.category.as_str()) {
            v[7].get_or_insert(0.0);
        }

        let hint = hints.get(fdc);
        let volume = !NO_VOLUME.contains(fdc);
        let cup = first(food, &["cup"]).filter(|_| volume);
        let tbsp = first(food, &["tbsp", "tablespoon"]).filter(|_| volume);
        let tsp = first(food, &["tsp", "teaspoon"]).filter(|_| volume);
        let fl_oz = first(food, &["fl oz"]).filter(|_| volume);
        let cup = cup
            .or(tbsp.map(|t| t * 16.0))
            .or(tsp.map(|t| t * 48.0))
            .or(fl_oz.map(|f| f * 8.0));
        let tbsp = tbsp.or(cup.map(|c| c / 16.0));
        let tsp = tsp.or(tbsp.map(|t| t / 3.0));
        let (each, each_label) = match hint.and_then(|h| h.each) {
            Some(label) => {
                let p = food
                    .portions
                    .iter()
                    .find(|p| p.label.starts_with(label))
                    .ok_or_else(|| anyhow::anyhow!("{fdc}: no portion \"{label}\""))?;
                (Some(p.grams_each), p.label.clone())
            }
            None => match food
                .portions
                .iter()
                .find(|p| starts_with_word(&p.label, &["medium"]))
            {
                Some(p) => (Some(p.grams_each), p.label.clone()),
                None => (None, String::new()),
            },
        };
        let clove = first(food, &["clove"]);
        let can = hint.and_then(|h| h.can_g).or_else(|| first(food, &["can"]));

        let _ = write!(
            out,
            "{fdc}\t{}\t{}",
            food.dataset,
            food.description.replace('\t', " ")
        );
        for x in v.iter().copied().chain([cup, tbsp, tsp, each, clove, can]) {
            let _ = write!(out, "\t{}", num(x));
        }
        let _ = writeln!(out, "\t{}", each_label.replace('\t', " "));
    }
    Ok(out)
}
