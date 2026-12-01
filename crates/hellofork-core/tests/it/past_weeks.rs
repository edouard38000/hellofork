//! Past weeks re-add (ticket #11): `menu.addToWeek` copies an existing Recipe's card onto a coming week's
//! Menu with no Agent run, and Past weeks still show what was picked and cooked.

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

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

/// `week`'s Menu from the fixture cards and Recipes, with Honey Garlic Chicken picked and cooked.
async fn cooked_week(store: &Store, week: &str) {
    for recipe in fixture::<Vec<Recipe>>("recipes.json") {
        store.save_recipe(&recipe).await.unwrap();
    }
    let menu: Menu = fixture("menu.json");
    store.start_menu(week, None).await.unwrap();
    for card in menu.cards {
        store.add_card(week, &card).await.unwrap();
    }
    store
        .set_menu_status(week, MenuStatus::Ready, None)
        .await
        .unwrap();
    store
        .set_picks(
            week,
            &[
                "r_honey_garlic_chicken".into(),
                "r_sweet_potato_tacos".into(),
            ],
            weeks::monday(week).unwrap(),
        )
        .await
        .unwrap();
    store
        .set_cooked(week, "r_honey_garlic_chicken", true)
        .await
        .unwrap();
}

#[tokio::test]
async fn re_add_copies_the_card_onto_an_empty_coming_week() {
    let store = Store::in_memory().await.unwrap();
    cooked_week(&store, "2026-W48").await;
    // Tuesday of 2026-W49: 2026-W48 is a Past week, 2026-W50 is empty.
    let today = date(2026, 12, 1);
    let past = store.past_weeks(today).await.unwrap();
    let source = past[0]
        .picks
        .iter()
        .find(|c| c.id == "r_honey_garlic_chicken")
        .unwrap()
        .clone();
    assert!(source.cooked);

    let menu = past_weeks::add_to_week(&store, "r_honey_garlic_chicken", "2026-W50", today)
        .await
        .unwrap();
    assert_eq!(menu.week, "2026-W50");
    assert_eq!(
        menu.status,
        MenuStatus::Ready,
        "one copied card is a finished Menu"
    );
    assert!(menu.picks.is_empty() && menu.job_id.is_none());
    assert_eq!(
        menu.cards,
        [RecipeCard {
            cooked: false,
            ..source
        }]
    );
    // The full Recipe is the same one, under the same id: the recipe route opens it.
    assert!(
        store
            .recipe("r_honey_garlic_chicken")
            .await
            .unwrap()
            .is_some()
    );
    // The Past week keeps its cooked mark.
    let past = store.past_weeks(today).await.unwrap();
    assert_eq!((past[0].week.picks, past[0].week.cooked), (2, 1));

    // Twice is the same as once; this week works too.
    let again = past_weeks::add_to_week(&store, "r_honey_garlic_chicken", "2026-W50", today)
        .await
        .unwrap();
    assert_eq!(again.cards.len(), 1);
    let this_week = past_weeks::add_to_week(&store, "r_sweet_potato_tacos", "2026-W49", today)
        .await
        .unwrap();
    assert_eq!(this_week.cards[0].id, "r_sweet_potato_tacos");
}

#[tokio::test]
async fn re_add_appends_to_a_written_menu_and_keeps_its_picks() {
    let store = Store::in_memory().await.unwrap();
    cooked_week(&store, "2026-W48").await;
    let today = date(2026, 12, 1);
    let mut menu: Menu = fixture("menu.json");
    store.start_menu("2026-W50", None).await.unwrap();
    for card in menu.cards.drain(1..) {
        store.add_card("2026-W50", &card).await.unwrap();
    }
    store
        .set_menu_status("2026-W50", MenuStatus::Ready, None)
        .await
        .unwrap();
    store
        .set_picks("2026-W50", &["r_sweet_potato_tacos".into()], today)
        .await
        .unwrap();

    let menu = past_weeks::add_to_week(&store, "r_honey_garlic_chicken", "2026-W50", today)
        .await
        .unwrap();
    let ids: Vec<_> = menu.cards.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "r_sweet_potato_tacos",
            "r_lemon_butter_salmon",
            "r_steak_fajita_bowls",
            "r_honey_garlic_chicken"
        ]
    );
    assert_eq!(menu.picks, ["r_sweet_potato_tacos"]);
    // Picking it afterwards works like any other card.
    let menu = store
        .set_picks(
            "2026-W50",
            &[
                "r_sweet_potato_tacos".into(),
                "r_honey_garlic_chicken".into(),
            ],
            today,
        )
        .await
        .unwrap();
    assert_eq!(menu.picks.len(), 2);
}

#[tokio::test]
async fn a_menu_being_written_keeps_writing_and_a_failed_empty_one_becomes_ready() {
    let store = Store::in_memory().await.unwrap();
    cooked_week(&store, "2026-W48").await;
    let today = date(2026, 12, 1);
    store
        .start_menu("2026-W50", Some("j_menu_w50"))
        .await
        .unwrap();
    let menu = past_weeks::add_to_week(&store, "r_honey_garlic_chicken", "2026-W50", today)
        .await
        .unwrap();
    assert_eq!(menu.status, MenuStatus::Writing);
    assert_eq!(menu.job_id.as_deref(), Some("j_menu_w50"));
    assert_eq!(menu.cards.len(), 1);

    store
        .set_menu_status("2026-W51", MenuStatus::Failed, None)
        .await
        .unwrap();
    let menu = past_weeks::add_to_week(&store, "r_honey_garlic_chicken", "2026-W51", today)
        .await
        .unwrap();
    assert_eq!(menu.status, MenuStatus::Ready);
    assert_eq!(menu.cards.len(), 1);
}

#[tokio::test]
async fn a_recipe_without_a_card_gets_one_from_the_recipe() {
    let store = Store::in_memory().await.unwrap();
    let recipe = fixture::<Vec<Recipe>>("recipes.json").remove(0);
    store.save_recipe(&recipe).await.unwrap();
    let menu = past_weeks::add_to_week(&store, &recipe.id, "2026-W50", date(2026, 12, 1))
        .await
        .unwrap();
    let card = &menu.cards[0];
    assert_eq!(card.id, recipe.id);
    assert_eq!(card.title, recipe.draft.title);
    assert_eq!(card.recipe_status, RecipeStatus::Ready);
    assert_eq!(card.label, None);
    assert!(!card.cooked);
}

#[tokio::test]
async fn past_weeks_and_unknown_recipes_are_refused() {
    let store = Store::in_memory().await.unwrap();
    cooked_week(&store, "2026-W48").await;
    let today = date(2026, 12, 1);
    let err = past_weeks::add_to_week(&store, "r_honey_garlic_chicken", "2026-W47", today)
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
    let err = past_weeks::add_to_week(&store, "r_nope", "2026-W50", today)
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
    assert_eq!(
        store.menu("2026-W50").await.unwrap().status,
        MenuStatus::Empty
    );
}

/// Through the core API, with no Agent chosen: a Menu write or swap would refuse ("Choose your Agent"), and
/// no job is started, so the re-add can't have run one.
#[tokio::test]
async fn menu_add_to_week_runs_no_agent() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::new(CoreConfig::new(dir.path().to_path_buf()));
    let store = core.store().await.unwrap();
    assert!(store.settings().await.unwrap().agent.is_none());
    let last_week = weeks::shift(&weeks::week_id(weeks::today()), -1).unwrap();
    let next_week = weeks::shift(&weeks::week_id(weeks::today()), 1).unwrap();
    cooked_week(store, &last_week).await;

    let value = core
        .call(
            "menu.addToWeek",
            json!({"recipeId": "r_honey_garlic_chicken", "week": next_week}),
        )
        .await
        .unwrap();
    let menu: Menu = serde_json::from_value(value).unwrap();
    assert_eq!(menu.week, next_week);
    assert_eq!(menu.cards[0].id, "r_honey_garlic_chicken");
    assert!(!menu.cards[0].cooked);
    assert!(store.recent_jobs(10).await.unwrap().is_empty());
}
