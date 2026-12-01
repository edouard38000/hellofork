//! Ordered weeks (ticket #112): `menu.markOrdered` marks a week Ordered (the person says they placed its Order on
//! Instacart) or takes the mark back. Only the person sets it, an Order run never does; an Ordered week shows in
//! Past weeks, even before it ends; the mark survives a restart. Each test uses its own weeks and data folder.

use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use hellofork_core::types::*;
use hellofork_core::{Core, CoreConfig, ErrorCode, Store, weeks};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

fn fixture<T: DeserializeOwned>(name: &str) -> T {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../src/data/fixtures")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
}

fn core(dir: &Path) -> Core {
    Core::new(CoreConfig::new(dir.to_path_buf()))
}

async fn call<T: DeserializeOwned>(core: &Core, method: &str, args: Value) -> T {
    let value = core
        .call(method, args)
        .await
        .unwrap_or_else(|e| panic!("{method}: {e}"));
    serde_json::from_value(value).unwrap()
}

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

/// `week`'s Menu from the fixture cards, with two picks.
async fn picked_week(store: &Store, week: &str) {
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
}

#[tokio::test]
async fn mark_and_unmark_through_the_core_api() {
    let dir = tempfile::tempdir().unwrap();
    let core = core(dir.path());
    // Its own week: twenty weeks ago, with nothing else stored.
    let week = weeks::shift(&weeks::week_id(weeks::today()), -20).unwrap();
    let listed = |past: &[PastWeek]| past.iter().any(|p| p.week.id == week);

    let marked: WeekSummary = call(
        &core,
        "menu.markOrdered",
        json!({ "week": week, "ordered": true }),
    )
    .await;
    assert_eq!(marked.id, week);
    assert!(marked.ordered);
    let at = marked.ordered_at.clone().expect("when it was marked");
    assert!(
        chrono::DateTime::parse_from_rfc3339(&at).is_ok(),
        "an RFC 3339 timestamp: {at}"
    );
    let past: Vec<PastWeek> = call(&core, "menu.listPastWeeks", Value::Null).await;
    let listed_week = past.iter().find(|p| p.week.id == week).unwrap();
    assert!(listed_week.week.ordered);
    assert_eq!(listed_week.week.ordered_at.as_deref(), Some(at.as_str()));

    // Marking it again keeps when it was first marked.
    let again: WeekSummary = call(
        &core,
        "menu.markOrdered",
        json!({ "week": week, "ordered": true }),
    )
    .await;
    assert_eq!(again.ordered_at.as_deref(), Some(at.as_str()));

    // Undo: the mark goes, and a week with nothing else stored leaves Past weeks.
    let undone: WeekSummary = call(
        &core,
        "menu.markOrdered",
        json!({ "week": week, "ordered": false }),
    )
    .await;
    assert!(!undone.ordered && undone.ordered_at.is_none());
    let past: Vec<PastWeek> = call(&core, "menu.listPastWeeks", Value::Null).await;
    assert!(!listed(&past), "{week} still listed: {past:?}");
    // Taking back a mark that isn't there changes nothing.
    let still: WeekSummary = call(
        &core,
        "menu.markOrdered",
        json!({ "week": week, "ordered": false }),
    )
    .await;
    assert!(!still.ordered);

    let err = core
        .call(
            "menu.markOrdered",
            json!({ "week": "2026-W54", "ordered": true }),
        )
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidArgs);
}

#[tokio::test]
async fn an_ordered_week_moves_to_past_weeks_and_an_order_run_alone_never_marks_it() {
    let store = Store::in_memory().await.unwrap();
    for recipe in fixture::<Vec<Recipe>>("recipes.json") {
        store.save_recipe(&recipe).await.unwrap();
    }
    // Tuesday of 2026-W49 (its own weeks here: W40 and W49).
    let today = date(2026, 12, 1);
    picked_week(&store, "2026-W40").await;
    picked_week(&store, "2026-W49").await;
    let mut order: OrderResult = fixture("order-result.json");
    order.week = "2026-W49".into();
    store.save_order(&order).await.unwrap();

    // A finished Order run is not Ordered: HelloFork can't see Instacart's checkout.
    let tabs = store.list_weeks(today).await.unwrap();
    assert_eq!(tabs[0].id, "2026-W49");
    assert!(!tabs[0].ordered && tabs[0].ordered_at.is_none());
    let ids = |past: &[PastWeek]| past.iter().map(|p| p.week.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&store.past_weeks(today).await.unwrap()), ["2026-W40"]);

    // "Did you place this order?" Yes: this week is listed in Past weeks, with its picks and Order, before it ends.
    let marked = store.set_ordered("2026-W49", true, today).await.unwrap();
    assert!(marked.ordered && marked.ordered_at.is_some());
    assert_eq!(marked.kind, WeekKind::Current);
    let past = store.past_weeks(today).await.unwrap();
    assert_eq!(ids(&past), ["2026-W49", "2026-W40"], "newest first");
    let w49 = &past[0];
    assert!(w49.week.ordered);
    assert_eq!(
        w49.picks.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        ["r_honey_garlic_chicken", "r_sweet_potato_tacos"]
    );
    assert_eq!(w49.order.as_ref(), Some(&order));
    assert!(!past[1].week.ordered, "only the marked week is Ordered");
    // The Menu tab says so too.
    assert!(store.list_weeks(today).await.unwrap()[0].ordered);

    // Undo from Past weeks: this week leaves Past weeks again; its picks and Order are untouched.
    let undone = store.set_ordered("2026-W49", false, today).await.unwrap();
    assert!(!undone.ordered && undone.ordered_at.is_none());
    assert_eq!(undone.picks, 2);
    assert_eq!(ids(&store.past_weeks(today).await.unwrap()), ["2026-W40"]);
    assert_eq!(
        store.latest_order("2026-W49").await.unwrap().as_ref(),
        Some(&order)
    );

    // A past week marked and unmarked stays in Past weeks, as every past week with a Menu does.
    store.set_ordered("2026-W40", true, today).await.unwrap();
    assert!(store.past_weeks(today).await.unwrap()[0].week.ordered);
    store.set_ordered("2026-W40", false, today).await.unwrap();
    let past = store.past_weeks(today).await.unwrap();
    assert_eq!(ids(&past), ["2026-W40"]);
    assert!(!past[0].week.ordered);
}

#[tokio::test]
async fn the_ordered_mark_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    // Its own week: thirty weeks ago.
    let week = weeks::shift(&weeks::week_id(weeks::today()), -30).unwrap();
    let at = {
        let core = core(dir.path());
        let marked: WeekSummary = call(
            &core,
            "menu.markOrdered",
            json!({ "week": week, "ordered": true }),
        )
        .await;
        // No close: the app may quit without one.
        marked.ordered_at.unwrap()
    };

    let core = core(dir.path());
    let past: Vec<PastWeek> = call(&core, "menu.listPastWeeks", Value::Null).await;
    let back = past
        .iter()
        .find(|p| p.week.id == week)
        .unwrap_or_else(|| panic!("{week} not listed after a restart: {past:?}"));
    assert!(back.week.ordered);
    assert_eq!(back.week.ordered_at.as_deref(), Some(at.as_str()));
}
