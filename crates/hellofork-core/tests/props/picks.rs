//! Generated weeks' picks for `build_box`: a few Recipes (from the shared fixture, with their
//! ingredients replaced), each with uses of a small set of ingredients in any contract unit, some
//! without an amount; water, which never gets a line; and neutral cooking oils, which merge into one.

use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::OnceLock;

use ephyra::Source;
use hellofork_core::recipes::PEOPLE;
use hellofork_core::types::{Ingredient, Recipe, Unit};

use super::amounts::UNITS;

/// Ingredients that are no Staple and name one food each, so their Box line is keyed by
/// `normalise_name` of the name ("Carrots" and "carrot" are one line).
pub const PLAIN: &[&str] = &[
    "Carrots",
    "carrot",
    "Chicken thighs",
    "Jasmine rice",
    "Cheddar cheese",
    "Ground beef",
    "Lemons",
    "Baby spinach",
    "Heavy cream",
    "Chickpeas",
];

/// Neutral cooking oils: one Box line, "cooking oil".
pub const OILS: &[&str] = &["Vegetable oil", "Canola oil", "Cooking oil"];

#[derive(Debug, Clone, PartialEq)]
pub struct Use {
    pub name: &'static str,
    pub amount: Option<f64>,
    pub unit: Unit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    /// 0 for a Recipe without its servings (the Box takes it as written).
    pub base_servings: u8,
    pub uses: Vec<Use>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Picks {
    pub people: u8,
    pub picks: Vec<Pick>,
}

pub fn template() -> &'static Recipe {
    static RECIPE: OnceLock<Recipe> = OnceLock::new();
    RECIPE.get_or_init(|| {
        let path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/data/fixtures/recipes.json");
        let mut all: Vec<Recipe> =
            serde_json::from_str(&std::fs::read_to_string(path).expect("fixture"))
                .expect("recipes");
        all.swap_remove(0)
    })
}

impl Picks {
    pub fn recipes(&self) -> Vec<Recipe> {
        self.picks
            .iter()
            .enumerate()
            .map(|(r, pick)| {
                let mut recipe = template().clone();
                recipe.id = format!("r_prop_{r}");
                recipe.draft.base_servings = pick.base_servings;
                recipe.draft.ingredients = pick
                    .uses
                    .iter()
                    .enumerate()
                    .map(|(i, u)| Ingredient {
                        id: format!("i{i}"),
                        name: u.name.to_string(),
                        amount: u.amount,
                        unit: u.unit,
                        pantry: false,
                        note: None,
                        contains: Vec::new(),
                    })
                    .collect();
                recipe
            })
            .collect()
    }
}

fn a_use(g: &mut Source) -> Use {
    let name = match g.int(0..=9u8) {
        0 => "Water",
        1 => *g.pick(OILS),
        _ => *g.pick(PLAIN),
    };
    let unit = *g.pick(&UNITS);
    let amount = if g.bool_with(0.1) {
        None
    } else {
        Some(match g.int(0..=2u8) {
            0 => f64::from(g.int(1..=16u32)) / 4.0,
            1 => f64::from(g.int(1..=9u32)) / 3.0,
            _ => f64::from(g.int(1..=600u32)),
        })
    };
    Use { name, amount, unit }
}

pub fn picks(g: &mut Source) -> Picks {
    let n = g.int(1..=4usize);
    let picks = (0..n)
        .map(|_| Pick {
            base_servings: *g.pick(&[0u8, 1, 2, 2, 2, 3, 4, 4, 6]),
            uses: (0..g.int(1..=8usize)).map(|_| a_use(g)).collect(),
        })
        .collect();
    Picks {
        people: *g.pick(&PEOPLE),
        picks,
    }
}

pub fn shrink_picks(p: &Picks, visit: &mut dyn FnMut(Picks) -> ControlFlow<()>) -> ControlFlow<()> {
    if p.picks.len() > 1 {
        for r in 0..p.picks.len() {
            let mut picks = p.picks.clone();
            picks.remove(r);
            visit(Picks { picks, ..p.clone() })?;
        }
    }
    for r in 0..p.picks.len() {
        if p.picks[r].uses.len() > 1 {
            for i in 0..p.picks[r].uses.len() {
                let mut picks = p.picks.clone();
                picks[r].uses.remove(i);
                visit(Picks { picks, ..p.clone() })?;
            }
        }
    }
    ControlFlow::Continue(())
}
