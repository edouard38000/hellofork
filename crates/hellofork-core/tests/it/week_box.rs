//! The week's Box from the shared fixtures (src/data/fixtures/recipes.json, the Recipes the Menu picks): merge,
//! US units, the Pantry split, the person's moves and ticks, search phrases and Cart Fill counts.

use std::path::PathBuf;

use hellofork_core::recipes::{PEOPLE, scale_recipe};
use hellofork_core::shopping::{BoxMarks, amount_label, build_box};
use hellofork_core::types::*;
use hellofork_core::{Core, CoreConfig, ErrorCode, weeks};
use serde_json::json;

fn recipes() -> Vec<Recipe> {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/data/fixtures/recipes.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).expect("recipes")
}

fn week_box(people: u8, marks: &BoxMarks) -> WeekBox {
    build_box("2026-W49".into(), people, &recipes(), &[], marks)
}

fn line<'a>(b: &'a WeekBox, name: &str) -> &'a BoxLine {
    b.lines
        .iter()
        .find(|l| l.name == name)
        .unwrap_or_else(|| panic!("no {name:?} in {:#?}", b.lines))
}

#[test]
fn two_recipes_sharing_an_ingredient_merge_into_one_line() {
    let b = week_box(2, &BoxMarks::default());
    let garlic = line(&b, "Garlic");
    assert_eq!((garlic.amount, garlic.unit), (Some(5.0), Unit::Clove)); // 3 + 2 cloves
    assert_eq!(
        garlic.recipe_ids,
        vec!["r_honey_garlic_chicken", "r_lemon_butter_salmon"]
    );
    assert_eq!(garlic.id, "garlic|clove");
    let oil = line(&b, "Olive oil");
    assert_eq!(
        (oil.amount, oil.unit, oil.pantry),
        (Some(0.25), Unit::Cup, true)
    ); // 2 + 1 + 1 tbsp: 4 tbsp reads ¼ cup on the unit ladder
    assert_eq!(b.lines.iter().filter(|l| l.name == "Salt").count(), 1);
    assert_eq!(b.recipe_ids.len(), 3);
}

#[test]
fn amounts_scale_to_the_plans_people() {
    let b = week_box(4, &BoxMarks::default());
    let chicken = line(&b, "Boneless skinless chicken breasts");
    // 24 oz reads 1½ lb, as on the recipe page for 4 (ticket 17, B2).
    assert_eq!((chicken.amount, chicken.unit), (Some(1.5), Unit::Lb));
    assert_eq!(chicken.needs.as_deref(), Some("1½ lb"));
    assert_eq!(line(&b, "Garlic").amount, Some(10.0));
    assert_eq!(line(&b, "Jasmine rice").amount, Some(1.5));
    assert_eq!(b.people, 4);
}

/// Every Order line at 3 people, exactly: amounts and units off by a rounding step or a unit fail here.
#[test]
fn every_order_line_has_its_exact_amount_for_three_people() {
    let b = week_box(3, &BoxMarks::default());
    let expected: &[(&str, f64, Unit)] = &[
        ("Boneless skinless chicken breasts", 1.25, Unit::Lb), // 18 oz
        ("Jasmine rice", 1.0, Unit::Cup),                      // 1⅛ cups: a tie goes to the smaller
        ("Broccoli florets", 12.0, Unit::Oz),
        ("Garlic", 8.0, Unit::Clove), // 7½ cloves
        ("Honey", 3.0, Unit::Tbsp),
        ("Soy sauce", 3.0, Unit::Tbsp),
        ("Rice vinegar", 1.5, Unit::Tbsp),
        ("Scallions", 3.0, Unit::Count),
        ("Cornstarch", 1.5, Unit::Tsp),
        ("Sweet potato", 1.5, Unit::Count),
        ("Black beans", 1.5, Unit::Can),
        ("Flour tortillas", 9.0, Unit::Count),
        ("Red onion", 1.5, Unit::Count),
        ("Limes", 3.0, Unit::Count),
        ("Sour cream", 0.33, Unit::Cup), // 6 tbsp
        ("Shredded Monterey Jack cheese", 3.0, Unit::Oz),
        ("Cilantro", 0.5, Unit::Oz), // ⅜ oz
        ("Skin-on salmon fillets", 15.0, Unit::Oz),
        ("Orzo", 1.0, Unit::Cup),
        ("Green beans", 9.0, Unit::Oz),
        ("Lemon", 1.5, Unit::Count),
        ("Grated Parmesan cheese", 0.33, Unit::Cup), // ⅜ cup
        ("Chicken broth", 0.75, Unit::Cup),          // 6 fl oz
        ("Fresh dill", 1.5, Unit::Tbsp),
    ];
    let order: Vec<&BoxLine> = b.lines.iter().filter(|l| !l.pantry).collect();
    assert_eq!(order.len(), expected.len(), "{order:#?}");
    for (name, amount, unit) in expected {
        let l = line(&b, name);
        assert!(!l.pantry, "{name}");
        assert_eq!((l.amount, l.unit), (Some(*amount), *unit), "{name}");
    }
}

/// A Box line from one recipe reads exactly as that recipe's page does for the Plan's people (`scale_recipe`), at
/// every people count the Plan offers.
#[test]
fn a_line_from_one_recipe_reads_as_its_recipe_page_at_every_people_count() {
    let recipes = recipes();
    for people in PEOPLE {
        let b = week_box(people, &BoxMarks::default());
        let mut checked = 0;
        for l in b.lines.iter().filter(|l| l.recipe_ids.len() == 1) {
            let Some(amount) = l.amount else { continue };
            let r = recipes.iter().find(|r| r.id == l.recipe_ids[0]).unwrap();
            let page = scale_recipe(r, people);
            let ing = page
                .recipe
                .draft
                .ingredients
                .iter()
                .find(|i| i.name == l.name)
                .unwrap_or_else(|| panic!("{} not on {}", l.name, r.id));
            assert_eq!(
                (ing.amount, ing.unit),
                (Some(amount), l.unit),
                "{} for {people}",
                l.name
            );
            checked += 1;
        }
        assert!(checked >= 20, "{checked} lines checked for {people}");
    }
}

#[test]
fn pantry_items_never_appear_in_the_order_lines() {
    let b = week_box(2, &BoxMarks::default());
    let mut pantry: Vec<&str> = b
        .lines
        .iter()
        .filter(|l| l.pantry)
        .map(|l| l.name.as_str())
        .collect();
    pantry.sort();
    // The Agent's flags (olive oil, salt, pepper, sugar, red pepper flakes) plus the Staples it didn't flag
    // (butter, chili powder, ground cumin).
    assert_eq!(
        pantry,
        vec![
            "Black pepper",
            "Butter",
            "Chili powder",
            "Ground cumin",
            "Olive oil",
            "Red pepper flakes",
            "Salt",
            "Sugar"
        ]
    );
    for l in &b.lines {
        assert!(!l.pantry_set_by_you && !l.checked, "{}", l.name);
    }
}

#[test]
fn moving_a_line_changes_which_lines_the_order_carries() {
    let mut marks = BoxMarks::default();
    marks.pantry.insert("butter|volume".into(), false);
    marks.pantry.insert("honey|volume".into(), true);
    marks.checked.insert("garlic|clove".into());
    let b = week_box(2, &marks);
    let butter = line(&b, "Butter");
    assert!(!butter.pantry && butter.pantry_set_by_you);
    let honey = line(&b, "Honey");
    assert!(honey.pantry && honey.pantry_set_by_you);
    assert!(line(&b, "Garlic").checked);
    let order: Vec<&str> = b
        .lines
        .iter()
        .filter(|l| !l.pantry)
        .map(|l| l.name.as_str())
        .collect();
    assert!(order.contains(&"Butter") && !order.contains(&"Honey"));
}

#[test]
fn each_order_line_carries_its_search_phrase_and_count() {
    let b = week_box(2, &BoxMarks::default());
    let cases: &[(&str, &str, u32, Option<&str>)] = &[
        (
            "Boneless skinless chicken breasts",
            "chicken breasts",
            1,
            Some("12 oz"),
        ),
        ("Jasmine rice", "jasmine rice", 1, None), // ¾ cup: one bag covers it
        ("Garlic", "garlic", 1, None),             // 5 cloves: one head
        ("Limes", "limes", 2, None),               // sold one by one
        ("Red onion", "red onion", 1, None),
        ("Black beans", "black beans", 1, None), // one can
        ("Flour tortillas", "flour tortillas", 1, Some("6")),
        ("Scallions", "scallions", 1, Some("2")),
        (
            "Shredded Monterey Jack cheese",
            "shredded monterey jack cheese",
            1,
            Some("2 oz"),
        ),
        ("Fresh dill", "fresh dill", 1, None),
        (
            "Skin-on salmon fillets",
            "skin on salmon fillets",
            1,
            Some("10 oz"),
        ),
        ("Chicken broth", "chicken broth", 1, None), // 4 fl oz
    ];
    for (name, phrase, count, needs) in cases {
        let l = line(&b, name);
        assert_eq!(
            (l.search_phrase.as_str(), l.count, l.needs.as_deref()),
            (*phrase, *count, *needs),
            "{name}"
        );
    }
}

#[test]
fn amount_labels_read_like_a_us_kitchen() {
    assert_eq!(amount_label(1.5, Unit::Lb), "1½ lb");
    assert_eq!(amount_label(24.0, Unit::Count), "24");
    assert_eq!(amount_label(2.0, Unit::Cup), "2 cups");
    assert_eq!(amount_label(0.6667, Unit::Cup), "⅔ cup");
    assert_eq!(amount_label(14.0, Unit::Clove), "14 cloves");
    // Size hints read like the line label: kitchen fractions, other decimals as they are.
    assert_eq!(amount_label(0.25, Unit::Oz), "¼ oz");
    assert_eq!(amount_label(1.3333, Unit::Cup), "1⅓ cups");
    assert_eq!(amount_label(2.75, Unit::Lb), "2¾ lb");
    assert_eq!(amount_label(0.12, Unit::Lb), "0.12 lb");
    assert_eq!(amount_label(2.4, Unit::Oz), "2.4 oz");
}

#[test]
fn box_lines_round_trip_as_the_contract_says() {
    let b = week_box(2, &BoxMarks::default());
    let json = serde_json::to_value(&b).unwrap();
    assert_eq!(json["lines"][0]["pantrySetByYou"], false);
    let back: WeekBox = serde_json::from_value(json).unwrap();
    assert_eq!(back, b);
}

#[tokio::test]
async fn the_core_refuses_a_week_that_is_not_an_iso_week() {
    let core = Core::new(CoreConfig::new(tempfile::tempdir().unwrap().keep()));
    let err = core.get_box("../../etc".into()).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidArgs);
    let err = core
        .set_checked("2026-W49/x".into(), "garlic|clove".into(), true)
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidArgs);
}

fn fixture<T: serde::de::DeserializeOwned>(name: &str) -> T {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../src/data/fixtures")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Through the core API and storage: the picks make the Box, a move and a tick survive a restart.
#[tokio::test]
async fn the_box_follows_the_picks_and_keeps_the_persons_marks() {
    let dir = tempfile::tempdir().unwrap();
    let week = weeks::week_id(weeks::today());
    {
        let core = Core::new(CoreConfig::new(dir.path().to_path_buf()));
        core.save_plan(fixture("plan.json")).await.unwrap();
        let store = core.store().await.unwrap();
        store.start_menu(&week, None).await.unwrap();
        let menu: Menu = fixture("menu.json");
        for card in &menu.cards {
            store.add_card(&week, card).await.unwrap();
        }
        store
            .set_menu_status(&week, MenuStatus::Ready, None)
            .await
            .unwrap();
        for r in recipes() {
            store.save_recipe(&r).await.unwrap();
        }
        core.set_picks(
            week.clone(),
            vec![
                "r_honey_garlic_chicken".into(),
                "r_lemon_butter_salmon".into(),
            ],
        )
        .await
        .unwrap();

        let b: WeekBox = serde_json::from_value(
            core.call("order.getBox", json!({ "week": week }))
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(line(&b, "Garlic").amount, Some(5.0));
        assert!(!line(&b, "Butter").pantry_set_by_you && line(&b, "Butter").pantry);

        core.set_pantry(week.clone(), "butter|volume".into(), false)
            .await
            .unwrap();
        let b = core
            .set_checked(week.clone(), "garlic|clove".into(), true)
            .await
            .unwrap();
        assert!(!line(&b, "Butter").pantry && line(&b, "Garlic").checked);
        let err = core
            .set_checked(week.clone(), "nope|count".into(), true)
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::NotFound);
    }
    let core = Core::new(CoreConfig::new(dir.path().to_path_buf()));
    let b = core.get_box(week).await.unwrap();
    let butter = line(&b, "Butter");
    assert!(!butter.pantry && butter.pantry_set_by_you);
    assert!(line(&b, "Garlic").checked);
    assert!(!line(&b, "Jasmine rice").checked);
}

/// A pick whose full Recipe is still being written isn't in the Box: the Order waits for it.
#[tokio::test]
async fn the_order_waits_for_every_picked_recipe() {
    let dir = tempfile::tempdir().unwrap();
    let week = weeks::week_id(weeks::today());
    let core = Core::new(CoreConfig::new(dir.path().to_path_buf()));
    core.save_plan(fixture("plan.json")).await.unwrap();
    let store = core.store().await.unwrap();
    store.start_menu(&week, None).await.unwrap();
    let menu: Menu = fixture("menu.json");
    for card in &menu.cards {
        store.add_card(&week, card).await.unwrap();
    }
    store
        .set_menu_status(&week, MenuStatus::Ready, None)
        .await
        .unwrap();
    let written = recipes()
        .into_iter()
        .find(|r| r.id == "r_honey_garlic_chicken")
        .unwrap();
    store.save_recipe(&written).await.unwrap();
    core.set_picks(
        week.clone(),
        vec![
            "r_honey_garlic_chicken".into(),
            "r_lemon_butter_salmon".into(),
        ],
    )
    .await
    .unwrap();

    assert_eq!(
        core.get_box(week.clone()).await.unwrap().recipe_ids.len(),
        1
    );
    let err = core.start_order(week.clone()).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
    assert!(
        err.message
            .contains("1 picked recipe is still being written"),
        "{}",
        err.message
    );

    // A Recipe that failed to write won't arrive: the refusal says so instead of "still being written".
    store
        .set_recipe_status("r_lemon_butter_salmon", RecipeStatus::Failed)
        .await
        .unwrap();
    let err = core.start_order(week).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
    assert!(
        err.message.contains("1 picked recipe couldn't be written"),
        "{}",
        err.message
    );
}

/// Water is never something to add to the Order (ticket #114): not in the Box's Pantry list, not on the Order, not on
/// the Store list, and no line to move to the Order either. Its own week and data folder.
#[tokio::test]
async fn water_stays_out_of_the_pantry_list_the_order_and_the_store_list() {
    let dir = tempfile::tempdir().unwrap();
    let week: WeekId = "2027-W03".into();
    let core = Core::new(CoreConfig::new(dir.path().to_path_buf()));
    core.save_plan(fixture("plan.json")).await.unwrap();
    let store = core.store().await.unwrap();
    store.start_menu(&week, None).await.unwrap();
    let menu: Menu = fixture("menu.json");
    for card in &menu.cards {
        store.add_card(&week, card).await.unwrap();
    }
    store
        .set_menu_status(&week, MenuStatus::Ready, None)
        .await
        .unwrap();
    let mut chicken = recipes()
        .into_iter()
        .find(|r| r.id == "r_honey_garlic_chicken")
        .unwrap();
    let like = chicken.draft.ingredients[0].clone();
    for (i, (name, pantry)) in [
        ("Water", true),
        ("boiling water", false),
        ("chicken broth or water", false),
    ]
    .into_iter()
    .enumerate()
    {
        chicken.draft.ingredients.push(Ingredient {
            id: format!("w{i}"),
            name: name.into(),
            amount: Some(1.0),
            unit: Unit::Cup,
            pantry,
            ..like.clone()
        });
    }
    store.save_recipe(&chicken).await.unwrap();
    core.set_picks(week.clone(), vec!["r_honey_garlic_chicken".into()])
        .await
        .unwrap();

    let b = core.get_box(week.clone()).await.unwrap();
    let watery = |name: &str| name.to_lowercase().contains("water");
    assert!(!b.lines.is_empty());
    assert!(
        b.lines.iter().all(|l| !watery(&l.name)),
        "{:?}",
        b.lines.iter().map(|l| &l.name).collect::<Vec<_>>()
    );
    let err = core
        .set_pantry(week.clone(), "water|volume".into(), false)
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
    let list = core.store_list(week).await.unwrap();
    assert!(!list.items.is_empty());
    assert!(
        list.items
            .iter()
            .all(|i| !watery(&i.name) && !watery(&i.search_phrase))
    );
}
