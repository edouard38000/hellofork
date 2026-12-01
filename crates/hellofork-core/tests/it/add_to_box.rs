//! Video import, "Add to my Box" (ticket #111): `videoImport.addToBox` puts a Recipe on a week's Menu and picks it
//! within the Plan's recipes per week, the way the Menu does. A full week answers `full` and changes nothing;
//! naming a pick to swap out makes room. Each test uses its own weeks.

use std::path::PathBuf;

use chrono::NaiveDate;
use hellofork_core::types::*;
use hellofork_core::{Core, CoreConfig, ErrorCode, Store, past_weeks, weeks};
use serde::de::DeserializeOwned;
use serde_json::json;

fn fixture<T: DeserializeOwned>(name: &str) -> T {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../src/data/fixtures")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
}

/// Tuesday of 2027-W01: 2027-W02 and 2027-W03 are the coming weeks, used by no other test.
fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, 1, 5).unwrap()
}

const IMPORTED: &str = "r_lemon_butter_salmon";

/// Every fixture Recipe stored, a Plan of `per_week` recipes, and `week`'s Menu holding every fixture card except
/// [`IMPORTED`], with `picks` picked.
async fn week_with(store: &Store, week: &str, per_week: u8, picks: &[&str]) {
    for recipe in fixture::<Vec<Recipe>>("recipes.json") {
        store.save_recipe(&recipe).await.unwrap();
    }
    let mut plan: Plan = fixture("plan.json");
    plan.recipes_per_week = per_week;
    store.save_plan(&plan).await.unwrap();
    let menu: Menu = fixture("menu.json");
    store.start_menu(week, None).await.unwrap();
    for card in menu.cards.iter().filter(|c| c.id != IMPORTED) {
        store.add_card(week, card).await.unwrap();
    }
    store
        .set_menu_status(week, MenuStatus::Ready, None)
        .await
        .unwrap();
    let picks: Vec<RecipeId> = picks.iter().map(|p| p.to_string()).collect();
    store.set_picks(week, &picks, today()).await.unwrap();
}

#[tokio::test]
async fn a_week_with_room_puts_it_on_the_menu_and_picks_it() {
    let store = Store::in_memory().await.unwrap();
    let week = "2027-W02";
    week_with(&store, week, 3, &["r_honey_garlic_chicken"]).await;

    let added = past_weeks::add_to_box(&store, IMPORTED, week, None, today())
        .await
        .unwrap();
    assert_eq!(added.outcome, AddToBoxOutcome::Picked);
    assert!(
        added.menu.cards.iter().any(|c| c.id == IMPORTED),
        "on the Menu"
    );
    assert_eq!(added.menu.picks, ["r_honey_garlic_chicken", IMPORTED]);
    assert_eq!(store.picks(week).await.unwrap(), added.menu.picks, "stored");

    // Asking again changes nothing.
    let again = past_weeks::add_to_box(&store, IMPORTED, week, None, today())
        .await
        .unwrap();
    assert_eq!(again.outcome, AddToBoxOutcome::Picked);
    assert_eq!(again.menu.picks, added.menu.picks);
    assert_eq!(again.menu.cards.len(), added.menu.cards.len());
}

#[tokio::test]
async fn a_full_week_answers_full_and_changes_nothing() {
    let store = Store::in_memory().await.unwrap();
    let week = "2027-W03";
    week_with(
        &store,
        week,
        2,
        &["r_honey_garlic_chicken", "r_sweet_potato_tacos"],
    )
    .await;
    let before = store.menu(week).await.unwrap();

    let added = past_weeks::add_to_box(&store, IMPORTED, week, None, today())
        .await
        .unwrap();
    assert_eq!(added.outcome, AddToBoxOutcome::Full);
    assert_eq!(added.menu, before, "the answer shows the week as it is");
    assert_eq!(store.menu(week).await.unwrap(), before, "nothing changed");
    assert!(!before.cards.iter().any(|c| c.id == IMPORTED));
}

#[tokio::test]
async fn swapping_one_out_makes_room_in_a_full_week() {
    let store = Store::in_memory().await.unwrap();
    let week = "2027-W02";
    week_with(
        &store,
        week,
        2,
        &["r_honey_garlic_chicken", "r_sweet_potato_tacos"],
    )
    .await;

    let added = past_weeks::add_to_box(
        &store,
        IMPORTED,
        week,
        Some("r_honey_garlic_chicken"),
        today(),
    )
    .await
    .unwrap();
    assert_eq!(added.outcome, AddToBoxOutcome::Picked);
    assert_eq!(added.menu.picks, ["r_sweet_potato_tacos", IMPORTED]);
    assert!(
        added
            .menu
            .cards
            .iter()
            .any(|c| c.id == "r_honey_garlic_chicken"),
        "the swapped-out card stays on the Menu"
    );

    // A swap-out that isn't picked is refused, and nothing changes.
    let before = store.menu(week).await.unwrap();
    let err = past_weeks::add_to_box(
        &store,
        "r_honey_garlic_chicken",
        week,
        Some("r_honey_garlic_chicken"),
        today(),
    )
    .await
    .unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
    assert_eq!(store.menu(week).await.unwrap(), before);
}

#[tokio::test]
async fn a_past_week_is_refused() {
    let store = Store::in_memory().await.unwrap();
    let err = past_weeks::add_to_box(&store, IMPORTED, "2026-W52", None, today())
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
}

/// Through the core API in Demo mode: no Agent runs and no job starts.
#[tokio::test]
async fn video_import_add_to_box_works_in_demo_with_no_agent_run() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::new(CoreConfig::new(dir.path().to_path_buf()));
    let store = core.store().await.unwrap();
    store
        .update_settings(SettingsPatch {
            agent: Some(Some(AgentKind::Demo)),
            ..Default::default()
        })
        .await
        .unwrap();
    let week = weeks::shift(&weeks::week_id(weeks::today()), 2).unwrap();
    for recipe in fixture::<Vec<Recipe>>("recipes.json") {
        store.save_recipe(&recipe).await.unwrap();
    }
    let mut plan: Plan = fixture("plan.json");
    plan.recipes_per_week = 2;
    store.save_plan(&plan).await.unwrap();

    let add = |recipe: &str, swap_out: Option<&str>| {
        core.call(
            "videoImport.addToBox",
            json!({"recipeId": recipe, "week": week, "swapOut": swap_out}),
        )
    };
    let first: AddToBox = serde_json::from_value(add(IMPORTED, None).await.unwrap()).unwrap();
    assert_eq!(first.outcome, AddToBoxOutcome::Picked);
    assert_eq!(first.menu.status, MenuStatus::Ready);
    assert_eq!(first.menu.picks, [IMPORTED]);
    // `swapOut` may be left out.
    let second: AddToBox = serde_json::from_value(
        core.call(
            "videoImport.addToBox",
            json!({"recipeId": "r_sweet_potato_tacos", "week": week}),
        )
        .await
        .unwrap(),
    )
    .unwrap();
    assert_eq!(second.menu.picks, [IMPORTED, "r_sweet_potato_tacos"]);
    let full: AddToBox =
        serde_json::from_value(add("r_honey_garlic_chicken", None).await.unwrap()).unwrap();
    assert_eq!(full.outcome, AddToBoxOutcome::Full);
    assert_eq!(full.menu.picks, second.menu.picks);
    let swapped: AddToBox =
        serde_json::from_value(add("r_honey_garlic_chicken", Some(IMPORTED)).await.unwrap())
            .unwrap();
    assert_eq!(
        swapped.menu.picks,
        ["r_sweet_potato_tacos", "r_honey_garlic_chicken"]
    );
    assert!(
        store.recent_jobs(10).await.unwrap().is_empty(),
        "no Agent run"
    );
}
