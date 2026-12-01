//! The shared scaling cases (src/data/fixtures/scaling-cases.json) through the core's scaler. `src/lib/lib.test.ts`
//! runs the same file through the front end's mirror (`src/lib/scale.ts`), so a change to one scaler without the
//! other fails a suite.

use std::collections::BTreeSet;
use std::path::PathBuf;

use hellofork_core::recipes::scale_amount;
use hellofork_core::types::Unit;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Expected {
    amount: Option<f64>,
    unit: Unit,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Case {
    amount: Option<f64>,
    unit: Unit,
    base_servings: u8,
    people: u8,
    expected: Expected,
}

fn cases() -> Vec<Case> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../src/data/fixtures/scaling-cases.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).expect("cases")
}

#[test]
fn every_shared_scaling_case_reads_as_written() {
    let cases = cases();
    let mut failed = Vec::new();
    for c in &cases {
        let factor = f64::from(c.people) / f64::from(c.base_servings);
        let got = match c.amount {
            Some(a) => {
                let (a, u) = scale_amount(a, c.unit, factor);
                (Some(a), u)
            }
            None => (None, c.unit),
        };
        let same_amount = match (got.0, c.expected.amount) {
            (Some(a), Some(b)) => (a - b).abs() < 1e-9,
            (None, None) => true,
            _ => false,
        };
        if !same_amount || got.1 != c.expected.unit {
            failed.push(format!(
                "{:?} {:?} for {} at {} people: got {:?} {:?}, expected {:?} {:?}",
                c.amount,
                c.unit,
                c.base_servings,
                c.people,
                got.0,
                got.1,
                c.expected.amount,
                c.expected.unit
            ));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn the_shared_cases_cover_every_unit_and_enough_ground() {
    let cases = cases();
    assert!(cases.len() >= 40, "{} cases", cases.len());
    let units: BTreeSet<String> = cases.iter().map(|c| format!("{:?}", c.unit)).collect();
    for unit in [
        Unit::Tsp,
        Unit::Tbsp,
        Unit::Cup,
        Unit::FlOz,
        Unit::Oz,
        Unit::Lb,
        Unit::G,
        Unit::Ml,
        Unit::Count,
        Unit::Clove,
        Unit::Can,
        Unit::Pinch,
    ] {
        assert!(units.contains(&format!("{unit:?}")), "no case in {unit:?}");
    }
}
