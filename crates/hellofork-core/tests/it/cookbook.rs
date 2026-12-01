//! The Cookbook and Ratings (ticket #108), through the core API: save and unsave round trip, ratings kept beside
//! the Cookbook, "put on a week" picking within the Plan's recipes per week, and Ratings steering new Menus: the
//! Agent's prompt carries the rated titles, and a dish rated 1-2 stars never lands on a new Menu (Demo too).
//! Imports landing in the Cookbook are checked in video_import.rs. Each test uses its own weeks.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use hellofork_core::agent::{AgentRunner, Finder};
use hellofork_core::menu::MenuWriter;
use hellofork_core::types::*;
use hellofork_core::{Core, CoreConfig, ErrorCode, Store};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::common::link_agent;

fn fixture<T: DeserializeOwned>(name: &str) -> T {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../src/data/fixtures")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
}

/// A core on its own data folder, with the fixture Recipes and Plan stored.
async fn core() -> (tempfile::TempDir, Core) {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::new(CoreConfig::new(dir.path().to_path_buf()));
    let store = core.store().await.unwrap();
    for recipe in fixture::<Vec<Recipe>>("recipes.json") {
        store.save_recipe(&recipe).await.unwrap();
    }
    store
        .save_plan(&fixture::<Plan>("plan.json"))
        .await
        .unwrap();
    (dir, core)
}

async fn call<T: DeserializeOwned>(core: &Core, method: &str, args: Value) -> T {
    let out = core
        .call(method, args)
        .await
        .unwrap_or_else(|e| panic!("{method}: {e}"));
    serde_json::from_value(out).unwrap()
}

const CHICKEN: &str = "r_honey_garlic_chicken";
const TACOS: &str = "r_sweet_potato_tacos";
const SALMON: &str = "r_lemon_butter_salmon";

#[tokio::test]
async fn save_and_unsave_round_trip_and_the_rating_stays() {
    let (_dir, core) = core().await;

    let none: CookbookStatus = call(&core, "cookbook.get", json!({"recipeId": CHICKEN})).await;
    assert_eq!(none.source, None);
    assert_eq!(none.rating, None);
    let list: Vec<CookbookEntry> = call(&core, "cookbook.list", Value::Null).await;
    assert!(list.is_empty(), "nothing saved yet: {list:?}");

    let saved: CookbookStatus = call(&core, "cookbook.save", json!({"recipeId": CHICKEN})).await;
    assert_eq!(saved.source, Some(CookbookSource::Saved));
    assert!(saved.saved_at.is_some());
    // Saving twice keeps it once, as first saved.
    let again: CookbookStatus = call(&core, "cookbook.save", json!({"recipeId": CHICKEN})).await;
    assert_eq!(again, saved);

    let rated: CookbookStatus =
        call(&core, "recipe.rate", json!({"id": CHICKEN, "stars": 4})).await;
    assert_eq!(rated.rating, Some(4));
    assert_eq!(rated.source, Some(CookbookSource::Saved));

    let list: Vec<CookbookEntry> = call(&core, "cookbook.list", Value::Null).await;
    assert_eq!(list.len(), 1);
    let entry = &list[0];
    assert_eq!(entry.card.id, CHICKEN);
    assert_eq!(entry.card.title, "Honey Garlic Chicken");
    assert_eq!(entry.card.recipe_status, RecipeStatus::Ready);
    assert!(
        !entry.card.picture.icons.is_empty(),
        "the card has its dish picture"
    );
    assert_eq!(entry.source, CookbookSource::Saved);
    assert_eq!(entry.rating, Some(4));

    let gone: CookbookStatus = call(&core, "cookbook.unsave", json!({"recipeId": CHICKEN})).await;
    assert_eq!(gone.source, None);
    assert_eq!(gone.saved_at, None);
    assert_eq!(gone.rating, Some(4), "unsaving keeps the rating");
    let list: Vec<CookbookEntry> = call(&core, "cookbook.list", Value::Null).await;
    assert!(list.is_empty());
}

#[tokio::test]
async fn unknown_recipes_and_out_of_range_stars_are_refused() {
    let (_dir, core) = core().await;
    let err = core
        .call("cookbook.save", json!({"recipeId": "r_nope"}))
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
    let err = core
        .call("recipe.rate", json!({"id": "r_nope", "stars": 3}))
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
    for stars in [0, 6] {
        let err = core
            .call("recipe.rate", json!({"id": CHICKEN, "stars": stars}))
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::Invalid, "{stars} stars");
    }
}

#[tokio::test]
async fn a_card_whose_recipe_isnt_written_can_be_saved_and_shows_its_status() {
    let (_dir, core) = core().await;
    let store = core.store().await.unwrap();
    let week = "2031-W08";
    let menu: Menu = fixture("menu.json");
    let fajitas = menu
        .cards
        .iter()
        .find(|c| c.id == "r_steak_fajita_bowls")
        .unwrap()
        .clone();
    store
        .add_card(
            week,
            &RecipeCard {
                recipe_status: RecipeStatus::Writing,
                ..fajitas.clone()
            },
        )
        .await
        .unwrap();

    let saved: CookbookStatus = call(&core, "cookbook.save", json!({"recipeId": fajitas.id})).await;
    assert_eq!(saved.source, Some(CookbookSource::Saved));
    let list: Vec<CookbookEntry> = call(&core, "cookbook.list", Value::Null).await;
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].card.title, fajitas.title);
    assert_eq!(list[0].card.recipe_status, RecipeStatus::Writing);
}

#[tokio::test]
async fn put_on_a_week_picks_it_within_the_plans_recipes_per_week() {
    let (_dir, core) = core().await;
    let store = core.store().await.unwrap();
    let mut plan: Plan = fixture("plan.json");
    plan.recipes_per_week = 2;
    store.save_plan(&plan).await.unwrap();
    for id in [CHICKEN, SALMON] {
        let _: CookbookStatus = call(&core, "cookbook.save", json!({"recipeId": id})).await;
    }

    // An empty week: the Recipe lands on its Menu and is picked.
    let week = "2031-W10";
    let added: AddToBox = call(
        &core,
        "cookbook.putOnWeek",
        json!({"recipeId": CHICKEN, "week": week, "swapOut": null}),
    )
    .await;
    assert_eq!(added.outcome, AddToBoxOutcome::Picked);
    assert_eq!(added.menu.picks, [CHICKEN]);
    assert!(added.menu.cards.iter().any(|c| c.id == CHICKEN));

    // Fill the week to the Plan's 2, then a third is refused as full and changes nothing.
    let _: AddToBox = call(
        &core,
        "cookbook.putOnWeek",
        json!({"recipeId": TACOS, "week": week, "swapOut": null}),
    )
    .await;
    let before = store.menu(week).await.unwrap();
    assert_eq!(before.picks, [CHICKEN, TACOS]);
    let full: AddToBox = call(
        &core,
        "cookbook.putOnWeek",
        json!({"recipeId": SALMON, "week": week, "swapOut": null}),
    )
    .await;
    assert_eq!(full.outcome, AddToBoxOutcome::Full);
    assert_eq!(store.menu(week).await.unwrap(), before, "nothing changed");

    // Swapping one out makes room.
    let swapped: AddToBox = call(
        &core,
        "cookbook.putOnWeek",
        json!({"recipeId": SALMON, "week": week, "swapOut": CHICKEN}),
    )
    .await;
    assert_eq!(swapped.outcome, AddToBoxOutcome::Picked);
    assert_eq!(swapped.menu.picks, [TACOS, SALMON]);
    assert!(swapped.menu.picks.len() <= 2);

    // A past week is refused.
    let err = core
        .call(
            "cookbook.putOnWeek",
            json!({"recipeId": CHICKEN, "week": "2020-W10", "swapOut": null}),
        )
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
}

// ---------------------------------------------------------------- Ratings steering new Menus

struct Fake {
    dir: tempfile::TempDir,
}

impl Fake {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        link_agent(dir.path(), "claude");
        Self { dir }
    }
    fn path(&self) -> &Path {
        self.dir.path()
    }
    fn runner(&self) -> AgentRunner {
        AgentRunner::with_finder(Finder::with_dirs(vec![
            self.path().to_path_buf(),
            PathBuf::from("/usr/bin"),
            PathBuf::from("/bin"),
        ]))
    }
    /// The answer for the n-th run, as Claude Code's stream-json.
    fn answer(&self, n: usize, answer: &str) {
        let out = format!(
            "{}\n{}\n",
            json!({"type": "system", "subtype": "init", "tools": ["Read"]}),
            json!({"type": "result", "subtype": "success", "is_error": false, "result": answer}),
        );
        std::fs::write(self.path().join(format!("out.{n}")), out).unwrap();
    }
    fn prompt(&self, n: usize) -> String {
        std::fs::read_to_string(self.path().join(format!("prompt.{n}"))).unwrap()
    }
}

fn card(title: &str, protein: &str) -> Value {
    json!({
        "title": title,
        "subtitle": "with Garlic Green Beans & Lemon Rice",
        "totalMinutes": 30,
        "calories": 620,
        "difficulty": "easy",
        "tags": ["Quick"],
        "preferences": ["meat_and_veggies"],
        "mainProtein": protein,
    })
}

/// A Job that never ends, not a slow one.
const HANG: Duration = Duration::from_secs(300);

/// Waits for the Job's end, however long a loaded runner takes (ticket #127: a 10 s budget ran out on CI). The
/// limit only catches a Job that never ends, so a hang fails here instead of at the suite's own timeout.
async fn finish(store: &Store, id: &str) -> Job {
    let start = Instant::now();
    loop {
        let job = store.job(id).await.unwrap().unwrap();
        if matches!(job.status, JobStatus::Done | JobStatus::Failed) {
            return job;
        }
        assert!(start.elapsed() < HANG, "job {id} never finished: {job:?}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// [`finish`], then waits for the full Recipes the Job set writing in the background (`MenuWriter::write_recipes`)
/// to be written, so the test's next write doesn't race them (ticket #127: "database is locked" on a loaded runner).
async fn finish_and_settle(store: &Store, id: &str) -> Job {
    let job = finish(store, id).await;
    let week = job.week.clone().unwrap();
    let start = Instant::now();
    loop {
        let menu = store.menu(&week).await.unwrap();
        let busy: Vec<&str> = menu
            .cards
            .iter()
            .filter(|c| matches!(c.recipe_status, RecipeStatus::Card | RecipeStatus::Writing))
            .map(|c| c.id.as_str())
            .collect();
        if busy.is_empty() {
            return job;
        }
        assert!(
            start.elapsed() < HANG,
            "{week}'s Recipes never settled: {busy:?}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn titles(menu: &Menu) -> Vec<String> {
    menu.cards.iter().map(|c| c.title.clone()).collect()
}

#[tokio::test]
async fn the_menu_prompt_carries_rated_titles_and_low_rated_dishes_never_come_back() {
    let (_dir, core) = core().await;
    let store = core.store().await.unwrap().clone();
    let mut plan: Plan = fixture("plan.json");
    plan.recipes_per_week = 2;
    store.save_plan(&plan).await.unwrap();
    let _: CookbookStatus = call(&core, "recipe.rate", json!({"id": CHICKEN, "stars": 1})).await;
    let _: CookbookStatus = call(&core, "recipe.rate", json!({"id": SALMON, "stars": 5})).await;
    let _: CookbookStatus = call(&core, "recipe.rate", json!({"id": TACOS, "stars": 3})).await;

    let fake = Fake::new();
    // The Agent writes the disliked dish anyway: the core drops it.
    fake.answer(
        1,
        &json!({"cards": [
            card("Honey Garlic Chicken", "chicken"),
            card("Seared Salmon Rice Bowl", "salmon"),
            card("Black Bean Tacos", "black beans"),
            card("Beef & Broccoli Stir-Fry", "beef"),
            card("Shrimp Scampi Linguine", "shrimp"),
            card("Turkey Chili", "turkey"),
            card("Chicken Fajita Bowls", "chicken"),
        ]})
        .to_string(),
    );
    let w = MenuWriter {
        store: store.clone(),
        runner: fake.runner(),
        agent: AgentKind::Claude,
    };
    let week = "2031-W20";
    let job = w.start_menu(week).await.unwrap();
    let done = finish(&store, &job.id).await;
    assert_eq!(done.status, JobStatus::Done, "{:?}", done.error);

    let prompt = fake.prompt(1);
    assert!(
        prompt.contains("Loved (4 or 5 stars): Lemon Butter Salmon."),
        "{prompt}"
    );
    assert!(
        prompt.contains("Disliked (1 or 2 stars): Honey Garlic Chicken."),
        "{prompt}"
    );
    assert!(
        !prompt.contains("Black Bean & Sweet Potato Tacos"),
        "3 stars is neither: {prompt}"
    );

    let menu = store.menu(week).await.unwrap();
    let on = titles(&menu);
    assert!(
        !on.iter().any(|t| t == "Honey Garlic Chicken"),
        "a dish rated 1 star came back: {on:?}"
    );
    assert_eq!(on.len(), 6, "{on:?}");
}

#[tokio::test]
async fn before_any_rating_the_prompt_has_no_ratings_lines() {
    let (_dir, core) = core().await;
    let store = core.store().await.unwrap().clone();
    let fake = Fake::new();
    fake.answer(
        1,
        &json!({"cards": [card("Turkey Chili", "turkey"), card("Shrimp Scampi Linguine", "shrimp")]})
            .to_string(),
    );
    let w = MenuWriter {
        store: store.clone(),
        runner: fake.runner(),
        agent: AgentKind::Claude,
    };
    let job = w.start_menu("2031-W22").await.unwrap();
    finish(&store, &job.id).await;
    assert!(!fake.prompt(1).contains("star ratings"));
}

#[tokio::test]
async fn in_demo_a_dish_rated_low_is_left_off_the_next_menu() {
    let (_dir, core) = core().await;
    let store = core.store().await.unwrap().clone();
    store
        .update_settings(SettingsPatch {
            agent: Some(Some(AgentKind::Demo)),
            ..Default::default()
        })
        .await
        .unwrap();
    let empty = tempfile::tempdir().unwrap();
    let w = MenuWriter {
        store: store.clone(),
        runner: AgentRunner::with_finder(Finder::with_dirs(vec![empty.path().to_path_buf()])),
        agent: AgentKind::Demo,
    };

    let job = w.start_menu("2031-W24").await.unwrap();
    assert_eq!(
        finish_and_settle(&store, &job.id).await.status,
        JobStatus::Done
    );
    let first = store.menu("2031-W24").await.unwrap();
    let disliked = first.cards[0].clone();
    // Rated from the card (Past weeks rates picks whose Recipe may not be written).
    let _: CookbookStatus =
        call(&core, "recipe.rate", json!({"id": disliked.id, "stars": 2})).await;

    let job = w.start_menu("2031-W25").await.unwrap();
    assert_eq!(
        finish_and_settle(&store, &job.id).await.status,
        JobStatus::Done
    );
    let next = titles(&store.menu("2031-W25").await.unwrap());
    assert!(!next.is_empty());
    assert!(
        !next.contains(&disliked.title),
        "{} came back: {next:?}",
        disliked.title
    );
}

#[tokio::test]
async fn in_demo_a_swap_leaves_out_a_dish_rated_low() {
    let (_dir, core) = core().await;
    let store = core.store().await.unwrap().clone();
    store
        .update_settings(SettingsPatch {
            agent: Some(Some(AgentKind::Demo)),
            ..Default::default()
        })
        .await
        .unwrap();
    let empty = tempfile::tempdir().unwrap();
    let w = MenuWriter {
        store: store.clone(),
        runner: AgentRunner::with_finder(Finder::with_dirs(vec![empty.path().to_path_buf()])),
        agent: AgentKind::Demo,
    };
    let plan: Plan = fixture("plan.json");

    // Week one: a swap brings a dish, which the person then rates 1 star.
    let job = w.start_menu("2031-W30").await.unwrap();
    assert_eq!(
        finish_and_settle(&store, &job.id).await.status,
        JobStatus::Done
    );
    let old = store.menu("2031-W30").await.unwrap().cards[0].clone();
    let job = w.start_swap("2031-W30", &old.id).await.unwrap();
    let job = finish_and_settle(&store, &job.id).await;
    assert_eq!(job.status, JobStatus::Done, "{:?}", job.error);
    let swapped_in = job.recipe_id.unwrap();
    let disliked = store
        .menu("2031-W30")
        .await
        .unwrap()
        .cards
        .into_iter()
        .find(|c| c.id == swapped_in)
        .unwrap();
    let _: CookbookStatus =
        call(&core, "recipe.rate", json!({"id": disliked.id, "stars": 1})).await;

    // Week two has the same Demo Menu: the same swap now skips the disliked dish, and only it.
    let job = w.start_menu("2031-W31").await.unwrap();
    assert_eq!(
        finish_and_settle(&store, &job.id).await.status,
        JobStatus::Done
    );
    let menu = store.menu("2031-W31").await.unwrap();
    let old = menu
        .cards
        .iter()
        .find(|c| c.title == old.title)
        .unwrap()
        .clone();
    let on_menu: std::collections::HashSet<String> = menu
        .cards
        .iter()
        .map(|c| hellofork_core::menu::norm(&c.title))
        .collect();
    let low = std::collections::HashSet::from([hellofork_core::menu::norm(&disliked.title)]);
    let expected = hellofork_core::agent::demo::swap(&plan, &old, &on_menu, &low).cards;
    let job = w.start_swap("2031-W31", &old.id).await.unwrap();
    let job = finish_and_settle(&store, &job.id).await;
    assert_eq!(job.status, JobStatus::Done, "{:?}", job.error);
    let now = titles(&store.menu("2031-W31").await.unwrap());
    assert!(
        !now.contains(&disliked.title),
        "{} came back: {now:?}",
        disliked.title
    );
    assert!(
        now.contains(&expected[0].title),
        "expected {} in {now:?}",
        expected[0].title
    );
}

// ---------------------------------------------------------------- Ticket #122

#[tokio::test]
async fn a_saved_card_stays_in_the_cookbook_after_its_menu_is_rewritten() {
    let (_dir, core) = core().await;
    let store = core.store().await.unwrap().clone();
    let mut plan: Plan = fixture("plan.json");
    plan.recipes_per_week = 2;
    store.save_plan(&plan).await.unwrap();
    let fake = Fake::new();
    fake.answer(
        1,
        &json!({"cards": [
            card("Seared Salmon Rice Bowl", "salmon"),
            card("Black Bean Tacos", "black beans"),
            card("Beef & Broccoli Stir-Fry", "beef"),
            card("Shrimp Scampi Linguine", "shrimp"),
            card("Turkey Chili", "turkey"),
            card("Chicken Fajita Bowls", "chicken"),
        ]})
        .to_string(),
    );
    fake.answer(
        2,
        &json!({"cards": [
            card("Pork Carnitas Bowls", "pork"),
            card("Tofu Pad Thai", "tofu"),
            card("Cod Fish Tacos", "cod"),
            card("Chicken Tikka Masala", "chicken"),
            card("Beef & Broccoli Stir-Fry", "beef"),
            card("Shrimp Scampi Linguine", "shrimp"),
        ]})
        .to_string(),
    );
    let w = MenuWriter {
        store: store.clone(),
        runner: fake.runner(),
        agent: AgentKind::Claude,
    };
    let week = "2031-W30";
    let job = w.start_menu(week).await.unwrap();
    assert_eq!(finish(&store, &job.id).await.status, JobStatus::Done);
    let first = store.menu(week).await.unwrap();
    let saved = first
        .cards
        .iter()
        .find(|c| c.title == "Turkey Chili")
        .unwrap()
        .clone();
    assert_eq!(saved.recipe_status, RecipeStatus::Card, "not written yet");
    let _: CookbookStatus = call(&core, "cookbook.save", json!({"recipeId": saved.id})).await;

    // "Write a new Menu" works exactly as before: every Agent card goes, the saved one too.
    let job = w.start_menu(week).await.unwrap();
    let done = finish(&store, &job.id).await;
    assert_eq!(done.status, JobStatus::Done, "{:?}", done.error);
    let on = titles(&store.menu(week).await.unwrap());
    assert!(!on.contains(&"Turkey Chili".to_string()), "{on:?}");
    assert!(!on.contains(&"Black Bean Tacos".to_string()), "{on:?}");
    assert_eq!(on.len(), 6, "{on:?}");

    // The Cookbook still lists it, from the copy kept with the save.
    let list: Vec<CookbookEntry> = call(&core, "cookbook.list", Value::Null).await;
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!(list[0].card.id, saved.id);
    assert_eq!(list[0].card.title, "Turkey Chili");
    assert_eq!(list[0].card.recipe_status, RecipeStatus::Card);
    assert!(!list[0].card.picture.icons.is_empty(), "its dish picture");
    // It can still be rated from the Cookbook.
    let rated: CookbookStatus =
        call(&core, "recipe.rate", json!({"id": saved.id, "stars": 5})).await;
    assert_eq!(rated.rating, Some(5));
}

/// The fixture honey garlic chicken as the Agent would answer it (a RecipeDraft).
fn draft_json() -> Value {
    let mut r: Value = fixture::<Vec<Value>>("recipes.json").remove(0);
    let o = r.as_object_mut().unwrap();
    for k in ["id", "picture", "ingredientIcons", "origin", "createdAt"] {
        o.remove(k);
    }
    r
}

#[tokio::test]
async fn a_saved_card_swapped_out_stays_in_the_cookbook_and_its_recipe_can_still_be_written() {
    let store = Store::in_memory().await.unwrap();
    store
        .save_plan(&fixture::<Plan>("plan.json"))
        .await
        .unwrap();
    store
        .update_settings(SettingsPatch {
            agent: Some(Some(AgentKind::Claude)),
            ..Default::default()
        })
        .await
        .unwrap();
    let week = "2031-W36";
    let menu: Menu = fixture("menu.json");
    let chicken = menu.cards.iter().find(|c| c.id == CHICKEN).unwrap().clone();
    let other = menu.cards.iter().find(|c| c.id != CHICKEN).unwrap().clone();
    store
        .add_card(
            week,
            &RecipeCard {
                recipe_status: RecipeStatus::Card,
                cooked: false,
                ..chicken.clone()
            },
        )
        .await
        .unwrap();
    hellofork_core::cookbook::save(&store, CHICKEN)
        .await
        .unwrap();
    // Saving leaves the Menu as it was.
    assert_eq!(store.menu(week).await.unwrap().cards.len(), 1);

    // Swapped out before its Recipe was written: no week holds the card any more.
    store.replace_card(week, CHICKEN, &other).await.unwrap();
    assert!(store.find_card(CHICKEN).await.unwrap().is_none());
    let list = hellofork_core::cookbook::list(&store).await.unwrap();
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!(list[0].card.title, chicken.title);
    assert_eq!(list[0].card.recipe_status, RecipeStatus::Card);

    // Opening it from the Cookbook writes its Recipe from the kept copy.
    let fake = Fake::new();
    fake.answer(1, &draft_json().to_string());
    let job = hellofork_core::recipes::write_now(&store, &fake.runner(), CHICKEN)
        .await
        .unwrap();
    assert_eq!(job.status, JobStatus::Done, "{:?}", job.error);
    assert_eq!(job.week, None);
    assert!(fake.prompt(1).contains(&chicken.title));
    assert!(store.recipe(CHICKEN).await.unwrap().is_some());
    let list = hellofork_core::cookbook::list(&store).await.unwrap();
    assert_eq!(list[0].card.recipe_status, RecipeStatus::Ready);
    // The Menu didn't change.
    let on = store.menu(week).await.unwrap();
    assert_eq!(on.cards.len(), 1);
    assert_eq!(on.cards[0].id, other.id);
}

#[tokio::test]
async fn a_dropped_low_rated_dish_is_replaced_so_the_menu_stays_full() {
    let (_dir, core) = core().await;
    let store = core.store().await.unwrap().clone();
    let mut plan: Plan = fixture("plan.json");
    plan.recipes_per_week = 2;
    store.save_plan(&plan).await.unwrap();
    let _: CookbookStatus = call(&core, "recipe.rate", json!({"id": CHICKEN, "stars": 2})).await;

    let fake = Fake::new();
    // Exactly the 6 cards asked for, one of them disliked: the core drops it and asks once more.
    fake.answer(
        1,
        &json!({"cards": [
            card("Honey Garlic Chicken", "chicken"),
            card("Seared Salmon Rice Bowl", "salmon"),
            card("Black Bean Tacos", "black beans"),
            card("Beef & Broccoli Stir-Fry", "beef"),
            card("Shrimp Scampi Linguine", "shrimp"),
            card("Turkey Chili", "turkey"),
        ]})
        .to_string(),
    );
    // The second answer repeats a card already on the Menu and the disliked dish: both are dropped too.
    fake.answer(
        2,
        &json!({"cards": [
            card("Turkey Chili", "turkey"),
            card("Honey Garlic Chicken", "chicken"),
            card("Pork Carnitas Bowls", "pork"),
        ]})
        .to_string(),
    );
    let w = MenuWriter {
        store: store.clone(),
        runner: fake.runner(),
        agent: AgentKind::Claude,
    };
    let week = "2031-W32";
    let job = w.start_menu(week).await.unwrap();
    let done = finish(&store, &job.id).await;
    assert_eq!(done.status, JobStatus::Done, "{:?}", done.error);

    let on = titles(&store.menu(week).await.unwrap());
    assert_eq!(on.len(), 6, "{on:?}");
    assert!(!on.contains(&"Honey Garlic Chicken".to_string()), "{on:?}");
    assert_eq!(on.last().map(String::as_str), Some("Pork Carnitas Bowls"));

    let more = fake.prompt(2);
    assert!(more.contains("Write 1 recipe card"), "{more}");
    assert!(more.contains("Write only new ones"), "{more}");
    assert!(more.contains("- Turkey Chili"), "{more}");
    assert!(
        more.contains("Disliked (1 or 2 stars): Honey Garlic Chicken."),
        "{more}"
    );
}

#[tokio::test]
async fn a_full_menu_with_low_ratings_asks_the_agent_only_once() {
    let (_dir, core) = core().await;
    let store = core.store().await.unwrap().clone();
    let mut plan: Plan = fixture("plan.json");
    plan.recipes_per_week = 2;
    store.save_plan(&plan).await.unwrap();
    let _: CookbookStatus = call(&core, "recipe.rate", json!({"id": CHICKEN, "stars": 1})).await;
    let fake = Fake::new();
    fake.answer(
        1,
        &json!({"cards": [
            card("Seared Salmon Rice Bowl", "salmon"),
            card("Black Bean Tacos", "black beans"),
            card("Beef & Broccoli Stir-Fry", "beef"),
            card("Shrimp Scampi Linguine", "shrimp"),
            card("Turkey Chili", "turkey"),
            card("Chicken Fajita Bowls", "chicken"),
        ]})
        .to_string(),
    );
    let w = MenuWriter {
        store: store.clone(),
        runner: fake.runner(),
        agent: AgentKind::Claude,
    };
    let job = w.start_menu("2031-W34").await.unwrap();
    assert_eq!(finish(&store, &job.id).await.status, JobStatus::Done);
    assert_eq!(store.menu("2031-W34").await.unwrap().cards.len(), 6);
    assert!(!fake.path().join("prompt.2").exists(), "no second run");
}
