//! Whole Recipes scaled for the recipe page's 2 / 3 / 4 / 6 people, against the tables in
//! `tests/fixtures/scaling/*.json` (HelloFork's own test Recipes, base servings 2): every ingredient's amount and
//! unit, and every step's text, through [`recipes::scale_recipe`]. `src/lib/scaling.test.ts` runs the same files
//! through the front end's mirror and `formatAmount`, so the two can't drift apart. Single amounts live in
//! `src/data/fixtures/scaling-cases.json` (`tests/it/scaling_cases.rs`); these tables are whole Recipes.
//!
//! Also the never-blank rule: every line of every fixture Recipe at every servings value reads a non-empty amount
//! or "to taste", and a draft with a null amount on any unit other than `to_taste` is refused by
//! [`recipes::check_draft`] with a message naming the ingredient (a null pinch reads "a pinch").

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

use hellofork_core::recipes::{self, PEOPLE};
use hellofork_core::types::{Recipe, RecipeDraft, Unit};
use hellofork_core::video::card_for;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fixture {
    #[serde(rename = "_comment")]
    comment: String,
    recipe: Recipe,
    expected: Vec<Table>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Table {
    people: u8,
    ingredients: Vec<Line>,
    steps: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    id: String,
    amount: Option<f64>,
    unit: Unit,
}

fn fixtures() -> Vec<(String, Fixture)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/scaling");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("tests/fixtures/scaling")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(&p).expect("fixture");
            let fixture = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
            (name, fixture)
        })
        .collect()
}

#[test]
fn every_fixture_recipe_scales_to_its_table_at_2_3_4_and_6() {
    let fixtures = fixtures();
    assert!(fixtures.len() >= 2, "{} fixture Recipes", fixtures.len());
    let mut failed = Vec::new();
    for (name, f) in &fixtures {
        assert_eq!(f.recipe.draft.base_servings, 2, "{name}: base servings");
        let people: Vec<u8> = f.expected.iter().map(|t| t.people).collect();
        assert_eq!(people, PEOPLE, "{name}: a table for each of 2, 3, 4, 6");
        for table in &f.expected {
            let scaled = recipes::scale_recipe(&f.recipe, table.people);
            let got = &scaled.recipe.draft;
            assert_eq!(
                got.ingredients.len(),
                table.ingredients.len(),
                "{name} at {}: ingredient count",
                table.people
            );
            for (ing, want) in got.ingredients.iter().zip(&table.ingredients) {
                assert_eq!(
                    ing.id, want.id,
                    "{name} at {}: ingredient order",
                    table.people
                );
                let same_amount = match (ing.amount, want.amount) {
                    (Some(a), Some(b)) => (a - b).abs() < 1e-9,
                    (None, None) => true,
                    _ => false,
                };
                if !same_amount || ing.unit != want.unit {
                    failed.push(format!(
                        "{name} at {}: {} ({}) is {:?} {:?}, expected {:?} {:?}",
                        table.people,
                        ing.name,
                        ing.id,
                        ing.amount,
                        ing.unit,
                        want.amount,
                        want.unit
                    ));
                }
            }
            assert_eq!(
                got.steps.len(),
                table.steps.len(),
                "{name} at {}: step count",
                table.people
            );
            for (step, want) in got.steps.iter().zip(&table.steps) {
                if &step.text != want {
                    failed.push(format!(
                        "{name} at {}: step {} reads {:?}, expected {:?}",
                        table.people, step.index, step.text, want
                    ));
                }
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn every_line_reads_an_amount_or_to_taste_at_every_servings_value() {
    for (name, f) in fixtures() {
        for people in PEOPLE {
            let scaled = recipes::scale_recipe(&f.recipe, people);
            for ing in &scaled.recipe.draft.ingredients {
                if ing.unit == Unit::ToTaste {
                    continue;
                }
                // Every other line shows a number (the labels themselves are checked by scaling.test.ts).
                assert!(
                    ing.amount.is_some_and(|a| a.is_finite() && a > 0.0),
                    "{name} at {people}: {} reads {:?} {:?}",
                    ing.name,
                    ing.amount,
                    ing.unit
                );
            }
        }
    }
}

#[test]
fn a_draft_with_a_null_amount_is_refused_naming_the_ingredient() {
    for (name, f) in fixtures() {
        let id = &f.recipe.id;
        let card = |draft: &RecipeDraft| card_for(id, draft, None, f.recipe.origin.clone());

        let mut draft = f.recipe.draft.clone();
        recipes::check_draft(&mut draft, &card(&f.recipe.draft), None)
            .unwrap_or_else(|e| panic!("{name}: the fixture Recipe is refused: {e}"));

        for (i, ing) in f.recipe.draft.ingredients.iter().enumerate() {
            let mut draft = f.recipe.draft.clone();
            draft.ingredients[i].amount = None;
            let result = recipes::check_draft(&mut draft, &card(&f.recipe.draft), None);
            match ing.unit {
                Unit::ToTaste => assert!(result.is_ok(), "{name}: {} to taste", ing.name),
                // A pinch with no amount is one pinch: it still reads "a pinch".
                Unit::Pinch => {
                    assert!(result.is_ok(), "{name}: {} pinch", ing.name);
                    assert_eq!(
                        draft.ingredients[i].amount,
                        Some(1.0),
                        "{name}: {}",
                        ing.name
                    );
                }
                _ => {
                    let Err(err) = result else {
                        panic!(
                            "{name}: a null amount on {} ({:?}) passed",
                            ing.name, ing.unit
                        )
                    };
                    assert!(
                        err.contains(&ing.name),
                        "{name}: the message doesn't name {}: {err}",
                        ing.name
                    );
                }
            }
        }
    }
}

#[test]
fn the_fixtures_cover_every_kitchen_unit_and_the_awkward_fractions() {
    let fixtures = fixtures();
    let mut base_units = HashSet::new();
    let mut base_amounts = Vec::new();
    let mut scaled_fractions = BTreeSet::new();
    for (name, f) in &fixtures {
        assert!(
            f.comment.contains("HelloFork's own test data"),
            "{name}: the header says the Recipe is HelloFork's own test data"
        );
        for ing in &f.recipe.draft.ingredients {
            base_units.insert(ing.unit);
            base_amounts.extend(ing.amount.map(|a| (a, ing.unit)));
        }
        for table in &f.expected {
            for line in &table.ingredients {
                if let Some(a) = line.amount {
                    scaled_fractions
                        .insert(((a.fract() * 100.0).round() as i64, line.unit == Unit::Count));
                }
            }
        }
    }
    for unit in [
        Unit::Oz,
        Unit::Lb,
        Unit::Cup,
        Unit::Tbsp,
        Unit::Tsp,
        Unit::Count,
        Unit::Clove,
        Unit::Can,
        Unit::Pinch,
        Unit::ToTaste,
    ] {
        assert!(base_units.contains(&unit), "no {unit:?} line");
    }
    // ⅛ and ⅜ cup, ⅔ tsp and 1½ counts written at the base servings.
    for (amount, unit) in [
        (0.125, Unit::Cup),
        (0.375, Unit::Cup),
        (0.67, Unit::Tsp),
        (1.5, Unit::Count),
    ] {
        assert!(
            base_amounts
                .iter()
                .any(|&(a, u)| u == unit && (a - amount).abs() < 1e-9),
            "no base {amount} {unit:?}"
        );
    }
    // Every kitchen fraction shows up in a scaled table, and counts land on halves.
    for hundredths in [25, 33, 50, 67, 75] {
        assert!(
            scaled_fractions.iter().any(|&(h, _)| h == hundredths),
            "no scaled amount ends in .{hundredths}"
        );
    }
    assert!(scaled_fractions.contains(&(50, true)), "no 1½-style count");
}
