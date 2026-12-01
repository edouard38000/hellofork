//! The Fill List and the Store list against the week's Box: every Order line (not Pantry) is on the Fill List
//! exactly once and on the Store list exactly once; no Pantry line and no unknown line is on either; no Fill
//! List entry stands for nothing. A Fill List entry may stand for several Box lines (same query, by design).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use hellofork_core::order::{fill_list, fill_sources, store_list};
use hellofork_core::shopping::{BoxMarks, build_box};
use hellofork_core::types::*;

fn recipes() -> Vec<Recipe> {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/data/fixtures/recipes.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).expect("recipes")
}

pub(crate) fn assert_covers(b: &WeekBox, case: &str) {
    let order: BTreeSet<&str> = b
        .lines
        .iter()
        .filter(|l| !l.pantry)
        .map(|l| l.id.as_str())
        .collect();
    let all: BTreeSet<&str> = b.lines.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(all.len(), b.lines.len(), "{case}: Box line ids are unique");
    assert!(!order.is_empty(), "{case}: the Box has Order lines");

    // Fill List: each Order line in exactly one entry, each entry stands for at least one Order line.
    let fill = fill_list(&fill_sources(b));
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for entry in &fill {
        assert!(
            !entry.line_ids.is_empty(),
            "{case}: {:?} stands for no Box line",
            entry.query
        );
        for id in &entry.line_ids {
            assert!(
                order.contains(id.as_str()),
                "{case}: {:?} carries {id:?}, not an Order line",
                entry.query
            );
            *seen.entry(id.as_str()).or_default() += 1;
        }
    }
    for id in &order {
        assert_eq!(
            seen.get(id).copied().unwrap_or(0),
            1,
            "{case}: Order line {id:?} on the Fill List"
        );
    }
    let queries: BTreeSet<&str> = fill.iter().map(|e| e.query.as_str()).collect();
    assert_eq!(
        queries.len(),
        fill.len(),
        "{case}: one Fill List entry per query"
    );

    // Store list: exactly one item per Order line, in the Box's order.
    let list = store_list(b, None);
    let items: Vec<&str> = list.items.iter().map(|i| i.line_id.as_str()).collect();
    let expected: Vec<&str> = b
        .lines
        .iter()
        .filter(|l| !l.pantry)
        .map(|l| l.id.as_str())
        .collect();
    assert_eq!(items, expected, "{case}: Store list = Order lines");
}

#[test]
fn every_order_line_is_on_the_fill_list_and_store_list_once_and_no_pantry_line_is() {
    let recipes = recipes();
    for people in [2u8, 3, 4, 6] {
        let b = build_box(
            "2026-W49".into(),
            people,
            &recipes,
            &[],
            &BoxMarks::default(),
        );
        assert_covers(&b, &format!("{people} people"));
    }
    // The person's moves: a staple back to the Order, an Order line to the Pantry.
    let mut marks = BoxMarks::default();
    marks.pantry.insert("butter|volume".into(), false);
    marks.pantry.insert("honey|volume".into(), true);
    let b = build_box("2026-W49".into(), 2, &recipes, &[], &marks);
    assert!(b.lines.iter().any(|l| l.name == "Butter" && !l.pantry));
    assert!(b.lines.iter().any(|l| l.name == "Honey" && l.pantry));
    assert_covers(&b, "moves");
    // An Order line moved to the Pantry and back again is on the Order once more.
    marks.pantry.insert("honey|volume".into(), false);
    let b = build_box("2026-W49".into(), 2, &recipes, &[], &marks);
    assert!(
        b.lines
            .iter()
            .any(|l| l.name == "Honey" && !l.pantry && l.pantry_set_by_you)
    );
    assert_covers(&b, "moved there and back");
    // Pantry staples from Settings.
    let b = build_box(
        "2026-W49".into(),
        4,
        &recipes,
        &["jasmine rice".into()],
        &BoxMarks::default(),
    );
    assert!(b.lines.iter().any(|l| l.name == "Jasmine rice" && l.pantry));
    assert_covers(&b, "settings staples");
}
