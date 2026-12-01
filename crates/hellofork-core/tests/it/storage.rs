//! Local storage (ticket #3): the Plan, Settings, weeks, Menus, picks, Recipes, Orders and jobs survive a
//! restart, weeks roll, and the storage-backed core API methods answer from the database.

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
    let text = std::fs::read_to_string(&path).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn core(dir: &Path) -> Core {
    Core::new(CoreConfig::new(dir.to_path_buf()))
}

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

/// The fixture Menu's cards, without their cooked marks.
fn cards() -> Vec<RecipeCard> {
    let menu: Menu = fixture("menu.json");
    menu.cards
        .into_iter()
        .map(|c| RecipeCard { cooked: false, ..c })
        .collect()
}

async fn put_menu(store: &Store, week: &str) {
    store.start_menu(week, Some("j_menu")).await.unwrap();
    for card in cards() {
        store.add_card(week, &card).await.unwrap();
    }
    store
        .set_menu_status(week, MenuStatus::Ready, None)
        .await
        .unwrap();
}

#[tokio::test]
async fn data_saved_through_the_core_api_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let this_week = weeks::week_id(weeks::today());
    let plan: Plan = fixture("plan.json");
    let recipes: Vec<Recipe> = fixture("recipes.json");
    // A finished job: unfinished ones end as failed on restart (see `jobs_cut_off_by_a_restart_end_failed`).
    let job: Job = fixture::<Vec<Job>>("jobs.json").remove(1);
    assert_eq!(job.status, JobStatus::Done);
    {
        let core = core(dir.path());
        assert_eq!(
            core.call("menu.getPlan", Value::Null).await.unwrap(),
            json!(null)
        );
        let saved = core
            .call("menu.savePlan", json!({ "plan": plan }))
            .await
            .unwrap();
        assert_eq!(saved, serde_json::to_value(&plan).unwrap());

        let store = core.store().await.unwrap();
        put_menu(store, &this_week).await;
        for r in &recipes {
            store.save_recipe(r).await.unwrap();
        }
        store.save_job(&job).await.unwrap();
        let menu: Menu = serde_json::from_value(
            core.call(
                "menu.setPicks",
                json!({ "week": this_week, "picks": ["r_lemon_butter_salmon", "r_honey_garlic_chicken"] }),
            )
            .await
            .unwrap(),
        )
        .unwrap();
        assert_eq!(
            menu.picks,
            ["r_lemon_butter_salmon", "r_honey_garlic_chicken"]
        );
        core.call(
            "settings.update",
            json!({ "patch": { "agent": "claude", "postalCode": "94110", "onboarded": true } }),
        )
        .await
        .unwrap();
        core.call("settings.update", json!({ "patch": {} }))
            .await
            .unwrap();
        // No close: the app may quit without one.
    }

    let core = core(dir.path());
    let back: Option<Plan> =
        serde_json::from_value(core.call("menu.getPlan", Value::Null).await.unwrap()).unwrap();
    assert_eq!(back, Some(plan));

    let menu: Menu = serde_json::from_value(
        core.call("menu.getMenu", json!({ "week": this_week }))
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(menu.status, MenuStatus::Ready);
    assert_eq!(menu.pick_limit, 3);
    assert_eq!(menu.job_id, None);
    assert_eq!(
        menu.cards.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        cards().iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        "cards keep their order"
    );
    assert_eq!(
        menu.picks,
        ["r_lemon_butter_salmon", "r_honey_garlic_chicken"]
    );

    let recipe: Option<Recipe> = serde_json::from_value(
        core.call("recipe.get", json!({ "id": "r_sweet_potato_tacos" }))
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        recipe.as_ref(),
        recipes.iter().find(|r| r.id == "r_sweet_potato_tacos")
    );
    assert_eq!(
        core.call("recipe.get", json!({ "id": "r_nope" }))
            .await
            .unwrap(),
        json!(null)
    );

    let settings: Settings =
        serde_json::from_value(core.call("settings.get", Value::Null).await.unwrap()).unwrap();
    assert_eq!(settings.agent, Some(AgentKind::Claude));
    assert_eq!(settings.postal_code.as_deref(), Some("94110"));
    assert!(settings.onboarded);

    let got: Job = serde_json::from_value(
        core.call("jobs.get", json!({ "id": job.id }))
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(got, job);
    let err = core
        .call("jobs.get", json!({ "id": "j_nope" }))
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);

    let tabs: Vec<WeekSummary> =
        serde_json::from_value(core.call("menu.listWeeks", Value::Null).await.unwrap()).unwrap();
    assert_eq!(tabs.len(), 3);
    assert_eq!(tabs[0].id, this_week);
    assert_eq!(tabs[0].kind, WeekKind::Current);
    assert_eq!(tabs[0].picks, 2);
    assert_eq!(tabs[1].kind, WeekKind::Upcoming);
    assert_eq!(tabs[1].menu_status, MenuStatus::Empty);
}

/// Ticket #25: jobs cut off when the app closed end as failed when Core opens its store, whatever their kind, and
/// the Menu and cards they left `writing` stop waiting for them.
#[tokio::test]
async fn jobs_cut_off_by_a_restart_end_failed() {
    let dir = tempfile::tempdir().unwrap();
    let jobs: Vec<Job> = fixture("jobs.json");
    let menu_job = jobs[0].clone(); // menu, writing
    let done = jobs[1].clone(); // video import, done
    let order = jobs[3].clone(); // order, waiting_for_you
    assert_eq!(menu_job.status, JobStatus::Writing);
    assert_eq!(order.status, JobStatus::WaitingForYou);
    let week = menu_job.week.clone().unwrap();
    let recipe_job = Job {
        id: "j_recipe_tacos".into(),
        kind: JobKind::Recipe,
        status: JobStatus::Writing,
        recipe_id: Some("r_steak_fajita_bowls".into()),
        week: Some(week.clone()),
        ..done.clone()
    };
    let swap = Job {
        id: "j_swap".into(),
        kind: JobKind::Swap,
        status: JobStatus::Queued,
        ..done.clone()
    };
    {
        let core = core(dir.path());
        let store = core.store().await.unwrap();
        store.start_menu(&week, Some(&menu_job.id)).await.unwrap();
        for card in cards() {
            store.add_card(&week, &card).await.unwrap();
        }
        for r in fixture::<Vec<Recipe>>("recipes.json") {
            store.save_recipe(&r).await.unwrap();
        }
        // A rewrite of a saved Recipe and a first write, both cut off.
        store
            .set_recipe_status("r_lemon_butter_salmon", RecipeStatus::Writing)
            .await
            .unwrap();
        store
            .set_recipe_status("r_steak_fajita_bowls", RecipeStatus::Writing)
            .await
            .unwrap();
        for job in [&menu_job, &done, &order, &recipe_job, &swap] {
            store.save_job(job).await.unwrap();
        }
        assert_eq!(store.unfinished_jobs().await.unwrap().len(), 4);
        // No close: the app quit mid-run.
    }

    let core = core(dir.path());
    let store = core.store().await.unwrap();
    assert!(store.unfinished_jobs().await.unwrap().is_empty());
    for job in [&menu_job, &order, &recipe_job, &swap] {
        let got: Job = serde_json::from_value(
            core.call("jobs.get", json!({ "id": job.id }))
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(got.status, JobStatus::Failed, "{}", job.id);
        assert_eq!(
            got.error.as_deref(),
            Some(hellofork_core::jobs::CLOSED_WHILE_RUNNING),
            "{}",
            job.id
        );
        assert_eq!(got.question, None, "{}", job.id);
        assert_eq!(got.kind, job.kind);
        assert_eq!(got.created_at, job.created_at);
    }
    assert_eq!(store.job(&done.id).await.unwrap(), Some(done.clone()));

    // Read from the store, not `menu.getMenu`, which settles on its own.
    let menu = store.menu(&week).await.unwrap();
    assert_eq!(menu.status, MenuStatus::Failed);
    assert_eq!(menu.job_id, None);
    let status = |id: &str| {
        menu.cards
            .iter()
            .find(|c| c.id == id)
            .unwrap()
            .recipe_status
    };
    assert_eq!(status("r_lemon_butter_salmon"), RecipeStatus::Ready);
    assert_eq!(status("r_steak_fajita_bowls"), RecipeStatus::Failed);
    assert_eq!(status("r_honey_garlic_chicken"), RecipeStatus::Ready);
    assert!(store.writing_recipe_ids().await.unwrap().is_empty());
    assert!(store.writing_menu_weeks().await.unwrap().is_empty());

    // A failed Order isn't waiting any more: answering it is refused, nothing gets filled.
    let err = core
        .call(
            "order.answer",
            json!({ "jobId": order.id, "answer": "keep_items" }),
        )
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
}

#[tokio::test]
async fn weeks_roll_into_past_weeks() {
    let store = Store::in_memory().await.unwrap();
    for week in ["2026-W47", "2026-W48", "2026-W49", "2026-W50"] {
        put_menu(&store, week).await;
    }
    let monday_w48 = date(2026, 11, 23);
    store
        .set_picks(
            "2026-W48",
            &[
                "r_steak_fajita_bowls".into(),
                "r_honey_garlic_chicken".into(),
            ],
            monday_w48,
        )
        .await
        .unwrap();
    store
        .set_cooked("2026-W48", "r_honey_garlic_chicken", true)
        .await
        .unwrap();
    let mut order: OrderResult = fixture("order-result.json");
    order.week = "2026-W48".into();
    store.save_order(&order).await.unwrap();

    // Tuesday of 2026-W49.
    let today = date(2026, 12, 1);
    let tabs = store.list_weeks(today).await.unwrap();
    let ids: Vec<_> = tabs.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, ["2026-W49", "2026-W50", "2026-W51"]);
    assert_eq!(
        tabs.iter().map(|w| w.kind).collect::<Vec<_>>(),
        [WeekKind::Current, WeekKind::Upcoming, WeekKind::Upcoming]
    );
    assert_eq!(tabs[0].label, "Nov 30 – Dec 6");
    assert_eq!(tabs[0].start_date, "2026-11-30");
    assert_eq!(tabs[0].end_date, "2026-12-06");
    assert_eq!(tabs[1].menu_status, MenuStatus::Ready);
    assert_eq!(tabs[2].menu_status, MenuStatus::Empty);

    let past = store.past_weeks(today).await.unwrap();
    let ids: Vec<_> = past.iter().map(|p| p.week.id.as_str()).collect();
    assert_eq!(ids, ["2026-W48", "2026-W47"], "newest first");
    let w48 = &past[0];
    assert_eq!(w48.week.kind, WeekKind::Past);
    assert_eq!(w48.week.label, "Nov 23 – 29");
    assert_eq!((w48.week.picks, w48.week.cooked), (2, 1));
    // An Order run alone never makes a week Ordered: only the person says so (`menu.markOrdered`).
    assert!(!w48.week.ordered && w48.week.ordered_at.is_none());
    assert_eq!(
        w48.picks
            .iter()
            .map(|c| (c.id.as_str(), c.cooked))
            .collect::<Vec<_>>(),
        [
            ("r_steak_fajita_bowls", false),
            ("r_honey_garlic_chicken", true)
        ]
    );
    assert_eq!(w48.order.as_ref(), Some(&order));
    assert!(past[1].picks.is_empty() && past[1].order.is_none());

    // A week later, this week is a Past week and the tabs move on.
    let next_week = date(2026, 12, 8);
    let ids: Vec<_> = store
        .list_weeks(next_week)
        .await
        .unwrap()
        .into_iter()
        .map(|w| w.id)
        .collect();
    assert_eq!(ids, ["2026-W50", "2026-W51", "2026-W52"]);
    let past = store.past_weeks(next_week).await.unwrap();
    assert_eq!(past[0].week.id, "2026-W49");
}

#[tokio::test]
async fn picks_follow_the_plan() {
    let store = Store::in_memory().await.unwrap();
    let today = date(2026, 12, 1);
    put_menu(&store, "2026-W49").await;
    let pick = |ids: &[&str]| ids.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let all = pick(&[
        "r_honey_garlic_chicken",
        "r_sweet_potato_tacos",
        "r_lemon_butter_salmon",
        "r_steak_fajita_bowls",
    ]);

    // No Plan yet: 3 per week.
    let err = store.set_picks("2026-W49", &all, today).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
    let mut plan: Plan = fixture("plan.json");
    plan.recipes_per_week = 4;
    store.save_plan(&plan).await.unwrap();
    let menu = store.set_picks("2026-W49", &all, today).await.unwrap();
    assert_eq!((menu.picks.len(), menu.pick_limit), (4, 4));

    let err = store
        .set_picks("2026-W49", &pick(&["r_nope"]), today)
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
    let twice = pick(&["r_sweet_potato_tacos", "r_sweet_potato_tacos"]);
    let err = store
        .set_picks("2026-W49", &twice, today)
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
    let err = store
        .set_picks("2026-W49", &[], date(2026, 12, 8))
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid, "past weeks can't change");
    let err = store.set_picks("2026-W99", &[], today).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidArgs);

    // Clearing picks works; failed calls changed nothing.
    assert_eq!(store.picks("2026-W49").await.unwrap(), all);
    let menu = store.set_picks("2026-W49", &[], today).await.unwrap();
    assert!(menu.picks.is_empty());

    plan.people = 5;
    assert_eq!(
        store.save_plan(&plan).await.unwrap_err().code,
        ErrorCode::Invalid
    );
}

#[tokio::test]
async fn cards_recipes_pictures_and_swaps() {
    let store = Store::in_memory().await.unwrap();
    let today = date(2026, 12, 1);
    store
        .start_menu("2026-W50", Some("j_menu_w50"))
        .await
        .unwrap();
    let mut card = cards().remove(0);
    card.recipe_status = RecipeStatus::Card;
    // The picture is drawn on every read, whatever was stored.
    let drawn = card.picture.clone();
    card.picture = DishPicture::default();
    store.add_card("2026-W50", &card).await.unwrap();
    card.picture = hellofork_core::pictures::dish(&card.title, &card.subtitle, &card.main_protein);
    assert_eq!(
        card.picture, drawn,
        "the fixture card holds the core's picture"
    );
    // Badges come from a written Recipe's nutrition: none while the card is only a card. So does the Price
    // estimate (ticket #107).
    card.badges = Vec::new();
    card.price_estimate = None;
    let menu = store.menu("2026-W50").await.unwrap();
    assert_eq!(menu.status, MenuStatus::Writing);
    assert_eq!(menu.job_id.as_deref(), Some("j_menu_w50"));
    assert_eq!(menu.cards, [card.clone()]);

    // Writing the full Recipe marks its card ready; card and Recipe draw the same picture.
    store
        .set_recipe_status(&card.id, RecipeStatus::Writing)
        .await
        .unwrap();
    let recipe = fixture::<Vec<Recipe>>("recipes.json").remove(0);
    assert_eq!(recipe.id, card.id);
    store.save_recipe(&recipe).await.unwrap();
    assert_eq!(
        store
            .card("2026-W50", &card.id)
            .await
            .unwrap()
            .unwrap()
            .recipe_status,
        RecipeStatus::Ready
    );
    assert_eq!(
        store.recipe(&card.id).await.unwrap().unwrap().picture,
        card.picture
    );
    // Once written, the card wears the Plan's nutrition goals its Recipe meets (ticket #142): none without a Plan.
    let written = store.card("2026-W50", &card.id).await.unwrap().unwrap();
    assert!(written.badges.is_empty(), "{:?}", written.badges);
    let mut plan: Plan = fixture("plan.json");
    plan.nutrition_goals = vec![NutritionGoal::HighProtein];
    store.save_plan(&plan).await.unwrap();
    let written = store.card("2026-W50", &card.id).await.unwrap().unwrap();
    assert!(
        written
            .badges
            .iter()
            .any(|b| b.goal == NutritionGoal::HighProtein && b.text == "High protein · 48 g"),
        "{:?}",
        written.badges
    );
    // ... and its Recipe's Price estimate (ticket #107).
    assert_eq!(
        written.price_estimate,
        hellofork_core::prices::recipe_estimate(&recipe.draft)
    );
    assert!(written.price_estimate.is_some());

    // A swap keeps the place and moves the pick to the new card.
    let second = cards().remove(1);
    store.add_card("2026-W50", &second).await.unwrap();
    store
        .set_picks("2026-W50", &[card.id.clone()], today)
        .await
        .unwrap();
    let swapped = cards().remove(3);
    store
        .replace_card("2026-W50", &card.id, &swapped)
        .await
        .unwrap();
    let menu = store.menu("2026-W50").await.unwrap();
    assert_eq!(
        menu.cards.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        [swapped.id.as_str(), second.id.as_str()]
    );
    assert_eq!(menu.picks, std::slice::from_ref(&swapped.id));
    let err = store
        .replace_card("2026-W50", &swapped.id, &second)
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid, "no two cards with one id");

    // Cooked marks belong to the week.
    let c = store
        .set_cooked("2026-W50", &second.id, true)
        .await
        .unwrap();
    assert!(c.cooked);
    put_menu(&store, "2026-W51").await;
    assert!(
        !store
            .card("2026-W51", &second.id)
            .await
            .unwrap()
            .unwrap()
            .cooked
    );
    assert_eq!(
        store
            .set_cooked("2026-W50", "r_nope", true)
            .await
            .unwrap_err()
            .code,
        ErrorCode::NotFound
    );
}

#[tokio::test]
async fn settings_defaults_and_patch() {
    let store = Store::in_memory().await.unwrap();
    let s = store.settings().await.unwrap();
    assert!(!s.onboarded && s.agent.is_none());
    assert!(s.staples.contains(&"salt".to_string()));

    let patch: SettingsPatch = serde_json::from_value(json!({
        "agent": "codex", "cookieBrowser": "firefox", "staples": ["salt"]
    }))
    .unwrap();
    let s = store.update_settings(patch).await.unwrap();
    assert_eq!(s.agent, Some(AgentKind::Codex));
    assert_eq!(s.cookie_browser, Some(CookieBrowser::Firefox));
    assert_eq!(s.staples, ["salt"]);

    let patch: SettingsPatch = serde_json::from_value(json!({ "cookieBrowser": null })).unwrap();
    let s = store.update_settings(patch).await.unwrap();
    assert_eq!(s.cookie_browser, None);
    assert_eq!(s.agent, Some(AgentKind::Codex), "absent fields stay");
}

#[tokio::test]
async fn settings_carry_the_core_default_staples() {
    use hellofork_core::store::DEFAULT_STAPLES;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hellofork.db");
    let store = Store::open_file(&path).await.unwrap();
    let s = store.settings().await.unwrap();
    assert_eq!(s.default_staples, DEFAULT_STAPLES);
    assert_eq!(
        s.staples, DEFAULT_STAPLES,
        "Settings start with the defaults"
    );

    // A saved list of the person's own keeps the defaults beside it, and the defaults are never stored.
    let patch: SettingsPatch = serde_json::from_value(json!({ "staples": ["cumin"] })).unwrap();
    let s = store.update_settings(patch).await.unwrap();
    assert_eq!(s.staples, ["cumin"]);
    assert_eq!(s.default_staples, DEFAULT_STAPLES);
    let raw = sqlx::SqlitePool::connect(&format!("sqlite://{}", path.display()))
        .await
        .unwrap();
    let stored: String = sqlx::query_scalar("SELECT body FROM settings WHERE id = 1")
        .fetch_one(&raw)
        .await
        .unwrap();
    assert!(!stored.contains("defaultStaples"), "{stored}");

    // A row saved with an older list (or before the field existed) reads the core's list.
    let mut old: Value = serde_json::from_str(&stored).unwrap();
    old["defaultStaples"] = json!(["lard"]);
    sqlx::query("UPDATE settings SET body = ? WHERE id = 1")
        .bind(old.to_string())
        .execute(&raw)
        .await
        .unwrap();
    raw.close().await;
    let s = store.settings().await.unwrap();
    assert_eq!(s.default_staples, DEFAULT_STAPLES);
    assert_eq!(s.staples, ["cumin"]);

    // Reset to defaults saves the list Settings carry.
    let patch = SettingsPatch {
        staples: Some(s.default_staples.clone()),
        ..Default::default()
    };
    assert_eq!(
        store.update_settings(patch).await.unwrap().staples,
        DEFAULT_STAPLES
    );

    // The shared fixture (the TS fakes' Settings) carries the same list.
    let fixture: Settings = fixture("settings.json");
    assert_eq!(fixture.default_staples, DEFAULT_STAPLES);
}

#[tokio::test]
async fn jobs_boxes_and_orders() {
    let store = Store::in_memory().await.unwrap();
    let jobs: Vec<Job> = fixture("jobs.json");
    for job in &jobs {
        store.save_job(job).await.unwrap();
    }
    let unfinished = store.unfinished_jobs().await.unwrap();
    assert!(unfinished.iter().all(|j| !matches!(
        j.status,
        JobStatus::Done | JobStatus::NoRecipe | JobStatus::Failed | JobStatus::Cancelled
    )));
    assert!(unfinished.iter().any(|j| j.id == "j_menu_w50"));

    let mut job = jobs[0].clone();
    job.status = JobStatus::Done;
    store.save_job(&job).await.unwrap();
    assert_eq!(store.job(&job.id).await.unwrap(), Some(job.clone()));
    assert!(
        !store
            .unfinished_jobs()
            .await
            .unwrap()
            .iter()
            .any(|j| j.id == job.id)
    );
    assert_eq!(store.recent_jobs(100).await.unwrap().len(), jobs.len());

    let week_box: WeekBox = fixture("box.json");
    assert_eq!(store.week_box(&week_box.week).await.unwrap(), None);
    store.save_box(&week_box).await.unwrap();
    assert_eq!(
        store.week_box(&week_box.week).await.unwrap(),
        Some(week_box)
    );

    let order: OrderResult = fixture("order-result.json");
    store.save_order(&order).await.unwrap();
    assert_eq!(store.order(&order.id).await.unwrap(), Some(order.clone()));
    let mut later = order.clone();
    later.id = "o_later".into();
    later.finished_at = "2030-01-01T00:00:00Z".into();
    store.save_order(&later).await.unwrap();
    assert_eq!(store.latest_order(&order.week).await.unwrap(), Some(later));
}

/// A Job of `week` (writing `recipe`, if any) that was `writing` when the app closed.
fn writing_job(id: &str, kind: JobKind, week: &str, recipe: Option<&str>) -> Job {
    let at = "2026-11-30T10:00:00Z".to_string();
    Job {
        id: id.into(),
        kind,
        status: JobStatus::Writing,
        step_label: "Writing".into(),
        progress: None,
        week: Some(week.into()),
        recipe_id: recipe.map(Into::into),
        order_id: None,
        source_url: None,
        question: None,
        error: None,
        created_at: at.clone(),
        updated_at: at,
    }
}

/// Ticket #54 (HK-24): the Recipe writes a restart cut off start again at the next start, picked cards first; a
/// Menu a restart cut off stays failed with Try again, and none of its cards gets an Agent run unasked.
#[cfg(unix)]
#[tokio::test]
async fn cut_off_recipe_writes_start_again_and_a_cut_off_menu_stays_failed() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    // A fake Agent CLI that saves each prompt and answers nothing, so each write ends quickly, failed.
    let agent = tempfile::tempdir().unwrap();
    let script = agent.path().join("claude");
    std::fs::write(
        &script,
        "#!/bin/sh\nDIR=\"$(cd \"$(dirname \"$0\")\" && pwd)\"\nn=1\n\
         while ! mkdir \"$DIR/run.$n\" 2>/dev/null; do n=$((n+1)); done\n\
         cat > \"$DIR/prompt.$n\"\nexit 1\n",
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let runs = || {
        (1..)
            .take_while(|n| agent.path().join(format!("run.{n}")).exists())
            .count()
    };
    let prompt =
        |n: usize| std::fs::read_to_string(agent.path().join(format!("prompt.{n}"))).unwrap();

    let dir = tempfile::tempdir().unwrap();
    let config = CoreConfig {
        agent_dirs: Some(vec![
            agent.path().to_path_buf(),
            PathBuf::from("/usr/bin"),
            PathBuf::from("/bin"),
        ]),
        ..CoreConfig::new(dir.path().to_path_buf())
    };
    let (week, cut) = ("2026-W49", "2026-W50");
    let recipe_job = writing_job(
        "j_recipe_chicken",
        JobKind::Recipe,
        week,
        Some("r_honey_garlic_chicken"),
    );
    let menu_job = writing_job("j_menu_cut", JobKind::Menu, cut, None);
    let cut_recipe_job = writing_job(
        "j_recipe_curry",
        JobKind::Recipe,
        cut,
        Some("r_cut_off_curry"),
    );
    {
        let core = Core::new(config.clone());
        let store = core.store().await.unwrap();
        store
            .update_settings(SettingsPatch {
                agent: Some(Some(AgentKind::Claude)),
                ..Default::default()
            })
            .await
            .unwrap();
        // This week: the Menu is in, its Recipes were being written in the background, two cards picked.
        store.start_menu(week, None).await.unwrap();
        for card in cards() {
            let card = RecipeCard {
                recipe_status: RecipeStatus::Card,
                ..card
            };
            store.add_card(week, &card).await.unwrap();
        }
        store
            .set_menu_status(week, MenuStatus::Ready, None)
            .await
            .unwrap();
        let picks = [
            "r_sweet_potato_tacos".to_string(),
            "r_lemon_butter_salmon".to_string(),
        ];
        store
            .set_picks(week, &picks, date(2026, 11, 30))
            .await
            .unwrap();
        store
            .set_recipe_status("r_honey_garlic_chicken", RecipeStatus::Writing)
            .await
            .unwrap();
        // Next week: the Menu job was cut off with one card in, and a write of that card too.
        store.start_menu(cut, Some(&menu_job.id)).await.unwrap();
        let curry = RecipeCard {
            id: "r_cut_off_curry".into(),
            title: "Cut Off Curry".into(),
            recipe_status: RecipeStatus::Writing,
            ..cards()[0].clone()
        };
        store.add_card(cut, &curry).await.unwrap();
        for job in [&recipe_job, &menu_job, &cut_recipe_job] {
            store.save_job(job).await.unwrap();
        }
        // No close: the app quit mid-write.
    }
    assert_eq!(runs(), 0);

    let core = Core::new(config);
    let store = core.store().await.unwrap();
    let start = Instant::now();
    while !(runs() == 4 && store.unfinished_jobs().await.unwrap().is_empty()) {
        assert!(
            start.elapsed() < Duration::from_secs(120),
            "{} runs so far (a loaded CI runner needs more than 30 s)",
            runs()
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(runs(), 4, "one write per card of this week, nothing else");
    // Picked cards first, then the rest of the Menu.
    assert!(prompt(1).contains("Sweet Potato"), "{}", prompt(1));
    assert!(prompt(2).contains("Lemon Butter Salmon"), "{}", prompt(2));
    assert!((1..=4).all(|n| !prompt(n).contains("Cut Off Curry")));
    for job in [&recipe_job, &menu_job, &cut_recipe_job] {
        let got = store.job(&job.id).await.unwrap().unwrap();
        assert_eq!(got.status, JobStatus::Failed, "{}", job.id);
        assert_eq!(
            got.error.as_deref(),
            Some(hellofork_core::jobs::CLOSED_WHILE_RUNNING),
            "{}",
            job.id
        );
    }
    let next = store.menu(cut).await.unwrap();
    assert_eq!(next.status, MenuStatus::Failed);
    assert_eq!(next.cards[0].recipe_status, RecipeStatus::Failed);
}

/// A result saved before #101 without a checkout link still gets one from `order.getResult`: the Store's Instacart
/// page, so the person always has the "Review and pay on Instacart" button. A saved link is kept as it is.
#[tokio::test]
async fn a_saved_order_without_a_checkout_link_reads_back_with_the_store_page() {
    let dir = tempfile::tempdir().unwrap();
    let core = core(dir.path());
    let mut order: OrderResult = fixture("order-result.json");
    order.checkout_url = None;
    core.store()
        .await
        .unwrap()
        .save_order(&order)
        .await
        .unwrap();
    let read = core
        .get_order_result(order.week.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        read.checkout_url.as_deref(),
        Some("https://www.instacart.com/store/safeway/storefront")
    );

    let kept: OrderResult = fixture("order-result.json");
    let mut later = kept.clone();
    later.id = "o_later".into();
    later.finished_at = "2030-01-01T00:00:00Z".into();
    core.store()
        .await
        .unwrap()
        .save_order(&later)
        .await
        .unwrap();
    let read = core
        .get_order_result(kept.week.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(read.checkout_url, kept.checkout_url);
}

/// Ticket #149: the `photos/` folder left from before #140 goes at start, and nothing else in the data folder does.
#[tokio::test]
async fn the_unused_photos_folder_goes_at_start_and_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("photos/sub")).unwrap();
    std::fs::write(dir.path().join("photos/r_1.jpg"), "jpeg").unwrap();
    std::fs::write(dir.path().join("photos/sub/r_2.jpg"), "jpeg").unwrap();
    std::fs::create_dir_all(dir.path().join("keep")).unwrap();
    std::fs::write(dir.path().join("keep/photos.jpg"), "kept").unwrap();
    std::fs::write(dir.path().join("photos.txt"), "kept").unwrap();

    core(dir.path()).store().await.unwrap();

    assert!(!dir.path().join("photos").exists());
    assert_eq!(
        std::fs::read_to_string(dir.path().join("keep/photos.jpg")).unwrap(),
        "kept"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("photos.txt")).unwrap(),
        "kept"
    );
    assert!(dir.path().join("hellofork.db").exists());
}

#[tokio::test]
async fn start_without_a_photos_folder_still_opens() {
    let dir = tempfile::tempdir().unwrap();
    core(dir.path()).store().await.unwrap();
    assert!(!dir.path().join("photos").exists());
    assert!(dir.path().join("hellofork.db").exists());
}

/// A `photos` link out of the data folder: only the link goes, never what it points at.
#[cfg(unix)]
#[tokio::test]
async fn a_photos_link_goes_but_not_its_target() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("mine.jpg"), "kept").unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.path().join("photos")).unwrap();

    core(dir.path()).store().await.unwrap();

    assert!(std::fs::symlink_metadata(dir.path().join("photos")).is_err());
    assert_eq!(
        std::fs::read_to_string(outside.path().join("mine.jpg")).unwrap(),
        "kept"
    );
}
