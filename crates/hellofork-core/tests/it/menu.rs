//! Menu writing and swaps (ticket #8) against a fake Agent CLI (the shell-script fake of
//! tests/common/mod.rs): Plan in, valid cards out with their drawn pictures, the
//! avoid-list in the prompt, picks surviving a swap, failures ending the job.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use hellofork_core::agent::{AgentRunner, Finder};
use hellofork_core::menu::{self, MenuWriter};
use hellofork_core::types::*;
use hellofork_core::{ErrorCode, Store, weeks};
use serde_json::json;

use crate::common::jobs::finish;
use crate::common::{assert_no_tools, link_agent};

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

fn plan() -> Plan {
    Plan {
        preferences: vec![Preference::MeatAndVeggies, Preference::QuickAndEasy],
        people: 2,
        recipes_per_week: 2,
        avoid_allergens: vec![Allergen::Peanuts],
        avoid_ingredients: vec!["mushrooms".into()],
        notes: "We like it a little spicy.".into(),
        diet: None,
        tastes: Tastes::default(),
        goals: vec![],
        nutrition_goals: vec![],
    }
}

/// A Plan with every taste field set, for the prompt snapshots and the dislike retry.
fn tasteful_plan() -> Plan {
    Plan {
        diet: Some(Diet::Flexitarian),
        tastes: Tastes {
            likes: vec![
                Taste::Cuisine(Cuisine::Mexican),
                Taste::Protein(Protein::Chicken),
                Taste::DishType(DishType::Bowls),
            ],
            dislikes: vec![
                Taste::Protein(Protein::Pork),
                Taste::Cuisine(Cuisine::Indian),
                Taste::DishType(DishType::Salads),
            ],
        },
        goals: vec![Goal::SaveMoney, Goal::CookAsAFamily],
        nutrition_goals: vec![NutritionGoal::HighProtein],
        ..plan()
    }
}

fn card(title: &str, protein: &str, minutes: u32) -> serde_json::Value {
    json!({
        "title": title,
        "subtitle": "with Garlic Green Beans & Lemon Rice",
        "totalMinutes": minutes,
        "calories": 620,
        "difficulty": "easy",
        "tags": ["Quick"],
        "preferences": ["meat_and_veggies"],
        "mainProtein": protein,
    })
}

fn six_cards() -> String {
    json!({"cards": [
        card("Honey Garlic Chicken", "chicken", 30),
        card("Seared Salmon Rice Bowl", "salmon", 25),
        card("Black Bean Tacos", "black beans", 20),
        card("Beef & Broccoli Stir-Fry", "beef", 30),
        card("Creamy Mushroom Penne", "mushrooms", 30),
        card("Shrimp Scampi Linguine", "shrimp", 25),
        card("Turkey Chili", "turkey", 40),
    ]})
    .to_string()
}

/// No Agent in Settings: the Recipe writing a Job starts in the background (`recipes::write_week`) stops before
/// writing anything, so [`finish`] alone leaves no write behind (no `finish_and_settle` here: the cards stay cards).
async fn writer(fake: &Fake) -> MenuWriter {
    let store = Store::in_memory().await.unwrap();
    store.save_plan(&plan()).await.unwrap();
    MenuWriter {
        store,
        runner: fake.runner(),
        agent: AgentKind::Claude,
    }
}

fn this_week() -> String {
    weeks::week_id(weeks::today())
}

#[tokio::test]
async fn the_agent_writes_a_menu_from_the_plan() {
    let fake = Fake::new();
    fake.answer(1, &six_cards());
    let w = writer(&fake).await;
    let week = this_week();
    // Hold the answer so the job is still writing when the second press comes.
    std::fs::write(fake.path().join("hold"), "").unwrap();

    let job = w.start_menu(&week).await.unwrap();
    assert_eq!(job.kind, JobKind::Menu);
    assert_eq!(job.status, JobStatus::Writing);
    assert_eq!(job.week.as_deref(), Some(week.as_str()));
    assert_eq!(
        job.progress.as_ref().map(|p| p.total),
        Some(6),
        "2 recipes a week: 6 cards"
    );
    let menu = w.store.menu(&week).await.unwrap();
    assert_eq!(menu.status, MenuStatus::Writing);
    assert_eq!(menu.job_id.as_deref(), Some(job.id.as_str()));
    // A second press while it runs returns the same job.
    assert_eq!(w.start_menu(&week).await.unwrap().id, job.id);
    std::fs::remove_file(fake.path().join("hold")).unwrap();

    let done = finish(&w.store, &job.id).await;
    assert_eq!(done.status, JobStatus::Done, "{:?}", done.error);

    // The prompt carries the Plan, its avoid-list and the picture rule.
    let prompt = fake.prompt(1);
    assert!(prompt.contains("Write 6 recipe cards"));
    assert!(prompt.contains("Never use: peanuts, mushrooms"));
    assert!(prompt.contains("Meat & Vegetables"));
    assert!(prompt.contains("We like it a little spicy."));
    assert!(prompt.contains("draws each card's picture"));
    assert!(!prompt.contains("photo"), "no photo search phrase any more");

    let menu = w.store.menu(&week).await.unwrap();
    assert_eq!(menu.status, MenuStatus::Ready);
    assert_eq!(menu.job_id, None);
    assert_eq!(menu.pick_limit, 2);
    let titles: Vec<&str> = menu.cards.iter().map(|c| c.title.as_str()).collect();
    // The mushroom card breaks the avoid-list; 6 cards at most.
    assert_eq!(
        titles,
        [
            "Honey Garlic Chicken",
            "Seared Salmon Rice Bowl",
            "Black Bean Tacos",
            "Beef & Broccoli Stir-Fry",
            "Shrimp Scampi Linguine",
            "Turkey Chili",
        ]
    );
    for c in &menu.cards {
        assert!(c.id.starts_with("r_"));
        assert_eq!(c.recipe_status, RecipeStatus::Card);
        assert_eq!(
            c.origin,
            Origin::Agent {
                agent: AgentKind::Claude
            }
        );
        assert!(!c.picture.icons.is_empty(), "every card gets a picture");
    }
    // 25 minutes: quick; 30 minutes and 620 calories: light.
    assert_eq!(menu.cards[1].label, Some(CardLabel::Quick));
    assert_eq!(menu.cards[0].label, Some(CardLabel::Light));
    // Drawn from the card itself: the same card always draws the same picture.
    assert_eq!(
        menu.cards[0].picture,
        hellofork_core::pictures::dish(
            "Honey Garlic Chicken",
            "with Garlic Green Beans & Lemon Rice",
            "chicken"
        )
    );
    assert_eq!(menu.cards[0].picture.icons[0], "chicken");

    // Picks persist through storage.
    let picks = vec![menu.cards[0].id.clone(), menu.cards[2].id.clone()];
    let menu = w
        .store
        .set_picks(&week, &picks, weeks::today())
        .await
        .unwrap();
    assert_eq!(menu.picks, picks);
}

#[tokio::test]
async fn a_swap_replaces_one_card_and_keeps_its_pick() {
    let fake = Fake::new();
    fake.answer(1, &six_cards());
    fake.answer(
        2,
        &json!({"cards": [card("Lemon Herb Cod", "cod", 25)]}).to_string(),
    );
    let w = writer(&fake).await;
    // A week of its own: a running swap blocks Menu writes of its week in every test of this binary.
    let week = weeks::shift(&this_week(), 4).unwrap();
    let job = w.start_menu(&week).await.unwrap();
    finish(&w.store, &job.id).await;
    let before = w.store.menu(&week).await.unwrap();
    let old = before.cards[1].clone();
    w.store
        .set_picks(&week, std::slice::from_ref(&old.id), weeks::today())
        .await
        .unwrap();

    let job = w.start_swap(&week, &old.id).await.unwrap();
    assert_eq!(job.kind, JobKind::Swap);
    let done = finish(&w.store, &job.id).await;
    assert_eq!(done.status, JobStatus::Done, "{:?}", done.error);

    let prompt = fake.prompt(2);
    assert!(
        prompt.contains("Seared Salmon Rice Bowl"),
        "the card going out"
    );
    assert!(
        prompt.contains("- Honey Garlic Chicken"),
        "the rest of the week"
    );
    assert!(prompt.contains("Never use: peanuts, mushrooms"));

    let after = w.store.menu(&week).await.unwrap();
    assert_eq!(after.cards.len(), before.cards.len());
    assert_eq!(after.cards[1].title, "Lemon Herb Cod");
    assert_eq!(done.recipe_id.as_ref(), Some(&after.cards[1].id));
    assert_eq!(after.picks, vec![after.cards[1].id.clone()]);
    assert_eq!(after.cards[0], before.cards[0]);
}

/// Writing cards needs no tool, and a person's own connectors can fill the Agent's context before it reads the
/// prompt: a Menu, its retry and a swap run without any.
#[tokio::test]
async fn a_menu_its_retry_and_a_swap_run_without_the_persons_tools() {
    let fake = Fake::new();
    let one_card = |c: serde_json::Value| json!({"cards": [c]}).to_string();
    // The Plan dislikes pork, so the first answer is asked again.
    fake.answer(1, &one_card(card("Pork Chops", "pork", 30)));
    fake.answer(2, &six_cards());
    fake.answer(3, &one_card(card("Lemon Herb Cod", "cod", 25)));
    let w = writer(&fake).await;
    w.store.save_plan(&tasteful_plan()).await.unwrap();
    // A week of its own: a running swap blocks Menu writes of its week in every test of this binary.
    let week = weeks::shift(&this_week(), 7).unwrap();
    let job = w.start_menu(&week).await.unwrap();
    let done = finish(&w.store, &job.id).await;
    assert_eq!(done.status, JobStatus::Done, "{:?}", done.error);
    let menu = w.store.menu(&week).await.unwrap();
    let job = w.start_swap(&week, &menu.cards[1].id).await.unwrap();
    let done = finish(&w.store, &job.id).await;
    assert_eq!(done.status, JobStatus::Done, "{:?}", done.error);

    for run in 1..=3 {
        assert_no_tools(fake.path(), run);
    }
}

#[tokio::test]
async fn a_swap_that_repeats_the_menu_fails_and_changes_nothing() {
    let fake = Fake::new();
    fake.answer(1, &six_cards());
    fake.answer(
        2,
        &json!({"cards": [card("Turkey Chili", "turkey", 40)]}).to_string(),
    );
    let w = writer(&fake).await;
    // A week of its own: a running swap blocks Menu writes of its week in every test of this binary.
    let week = weeks::shift(&this_week(), 5).unwrap();
    let job = w.start_menu(&week).await.unwrap();
    finish(&w.store, &job.id).await;
    let before = w.store.menu(&week).await.unwrap();

    let job = w.start_swap(&week, &before.cards[0].id).await.unwrap();
    let done = finish(&w.store, &job.id).await;
    assert_eq!(done.status, JobStatus::Failed);
    assert!(done.error.unwrap().contains("repeated"));
    assert_eq!(w.store.menu(&week).await.unwrap(), before);
}

#[tokio::test]
async fn an_unusable_answer_fails_the_menu() {
    let fake = Fake::new();
    fake.answer(1, "Sorry, I can't.");
    fake.answer(2, "Still no.");
    let w = writer(&fake).await;
    let week = this_week();
    let job = w.start_menu(&week).await.unwrap();
    let done = finish(&w.store, &job.id).await;
    assert_eq!(done.status, JobStatus::Failed);
    assert!(done.error.is_some());
    assert_eq!(
        w.store.menu(&week).await.unwrap().status,
        MenuStatus::Failed
    );
}

#[tokio::test]
async fn no_plan_no_menu_and_no_past_weeks() {
    let fake = Fake::new();
    let mut w = writer(&fake).await;
    let past = weeks::shift(&this_week(), -1).unwrap();
    let err = w.start_menu(&past).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);

    w.store = Store::in_memory().await.unwrap();
    let err = w.start_menu(&this_week()).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
    assert!(err.message.contains("Plan"));
    let err = w.start_swap(&this_week(), "r_nope").await.unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
}

#[tokio::test]
async fn a_menu_left_writing_by_a_closed_app_becomes_failed() {
    let fake = Fake::new();
    fake.answer(1, &six_cards());
    let w = writer(&fake).await;
    let week = this_week();
    // As the last run of the app left it: a writing Menu whose job no longer runs.
    let job = Job {
        id: "j_menu_dead".into(),
        kind: JobKind::Menu,
        status: JobStatus::Writing,
        step_label: "Your Agent is writing 6 recipes".into(),
        progress: None,
        week: Some(week.clone()),
        recipe_id: None,
        order_id: None,
        source_url: None,
        question: None,
        error: None,
        created_at: hellofork_core::store::now(),
        updated_at: hellofork_core::store::now(),
    };
    w.store.save_job(&job).await.unwrap();
    w.store.start_menu(&week, Some(&job.id)).await.unwrap();

    w.settle(&week).await.unwrap();
    assert_eq!(
        w.store.menu(&week).await.unwrap().status,
        MenuStatus::Failed
    );
    let dead = w.store.job(&job.id).await.unwrap().unwrap();
    assert_eq!(dead.status, JobStatus::Failed);
    assert!(dead.error.unwrap().contains("closed"));

    // Writing it again starts a new job instead of handing back the dead one. The fake Agent holds its answer
    // until the swap below is refused, so the write is still running then (in one test binary with every other
    // test, a quick write could otherwise end first).
    std::fs::write(fake.path().join("hold"), "").unwrap();
    let again = w.start_menu(&week).await.unwrap();
    assert_ne!(again.id, job.id);
    // No swap while the Menu is being written.
    let err = w.start_swap(&week, "r_any").await.unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
    std::fs::remove_file(fake.path().join("hold")).unwrap();
    assert_eq!(finish(&w.store, &again.id).await.status, JobStatus::Done);
}

/// The fixture Recipes (`src/data/fixtures/recipes.json`): Honey Garlic Chicken (the Agent's) and Lemon
/// Butter Salmon (a Video import) among them.
fn fixture_recipes() -> Vec<Recipe> {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/data/fixtures/recipes.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[tokio::test]
async fn a_new_menu_keeps_the_cards_the_person_brought_and_their_picks() {
    let fake = Fake::new();
    fake.answer(1, &six_cards());
    fake.answer(2, &six_cards());
    let w = writer(&fake).await;
    w.store
        .save_plan(&Plan {
            recipes_per_week: 3,
            ..plan()
        })
        .await
        .unwrap();
    // Next week: the other tests swap on this week, and a running swap (process-wide) blocks a Menu write.
    let week = weeks::shift(&this_week(), 1).unwrap();
    let job = w.start_menu(&week).await.unwrap();
    assert_eq!(finish(&w.store, &job.id).await.status, JobStatus::Done);
    let agent_pick = w.store.menu(&week).await.unwrap().cards[1].clone();

    // Brought back from Past weeks ("Cook again") and imported from a video.
    let recipes = fixture_recipes();
    for r in &recipes {
        w.store.save_recipe(r).await.unwrap();
    }
    hellofork_core::past_weeks::add_to_week(
        &w.store,
        "r_honey_garlic_chicken",
        &week,
        weeks::today(),
    )
    .await
    .unwrap();
    let salmon = recipes
        .iter()
        .find(|r| r.id == "r_lemon_butter_salmon")
        .unwrap();
    let video_card =
        hellofork_core::video::card_for(&salmon.id, &salmon.draft, salmon.origin.clone());
    w.store.add_card(&week, &video_card).await.unwrap();
    let picks = vec![
        agent_pick.id.clone(),
        "r_honey_garlic_chicken".to_string(),
        "r_lemon_butter_salmon".to_string(),
    ];
    w.store
        .set_picks(&week, &picks, weeks::today())
        .await
        .unwrap();

    // "Write a new Menu": the Agent's cards go, with their pick; the person's stay, picked.
    let job = w.start_menu(&week).await.unwrap();
    let writing = w.store.menu(&week).await.unwrap();
    assert_eq!(writing.status, MenuStatus::Writing);
    let kept: Vec<&str> = writing.cards.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(kept, ["r_honey_garlic_chicken", "r_lemon_butter_salmon"]);
    assert_eq!(
        writing.picks,
        ["r_honey_garlic_chicken", "r_lemon_butter_salmon"]
    );

    let done = finish(&w.store, &job.id).await;
    assert_eq!(done.status, JobStatus::Done, "{:?}", done.error);
    let menu = w.store.menu(&week).await.unwrap();
    assert_eq!(menu.status, MenuStatus::Ready);
    assert_eq!(
        menu.picks,
        ["r_honey_garlic_chicken", "r_lemon_butter_salmon"]
    );
    assert!(menu.cards.iter().all(|c| c.id != agent_pick.id));
    let titles: Vec<&str> = menu.cards.iter().map(|c| c.title.as_str()).collect();
    // The kept cards first, then the Agent's new ones, without a second Honey Garlic Chicken.
    assert_eq!(
        titles,
        [
            "Honey Garlic Chicken",
            "Lemon Butter Salmon",
            "Seared Salmon Rice Bowl",
            "Black Bean Tacos",
            "Beef & Broccoli Stir-Fry",
            "Shrimp Scampi Linguine",
            "Turkey Chili",
        ]
    );
    assert!(fake.prompt(2).contains("Write 9 recipe cards"));

    // A third write still keeps them: they stay the person's.
    fake.answer(3, &six_cards());
    let job = w.start_menu(&week).await.unwrap();
    assert_eq!(finish(&w.store, &job.id).await.status, JobStatus::Done);
    let menu = w.store.menu(&week).await.unwrap();
    assert_eq!(
        menu.picks,
        ["r_honey_garlic_chicken", "r_lemon_butter_salmon"]
    );
    assert_eq!(menu.cards.len(), 7);
}

#[tokio::test]
async fn a_menu_that_fails_at_once_keeps_its_reason() {
    // No Agent installed: the runner finds no `claude`, so the Menu job fails before anyone polls it.
    let fake = Fake::new();
    let mut w = writer(&fake).await;
    w.runner = AgentRunner::with_finder(Finder::with_dirs(Vec::new()));
    let week = this_week();
    let job = w.start_menu(&week).await.unwrap();
    let done = finish(&w.store, &job.id).await;
    assert_eq!(done.status, JobStatus::Failed);
    let reason = done.error.unwrap();
    assert!(reason.contains("not installed"), "{reason}");

    // The first read of the Menu already says why.
    let menu = menu::view(&w.store, &week).await.unwrap();
    assert_eq!(menu.status, MenuStatus::Failed);
    assert_eq!(menu.error.as_deref(), Some(reason.as_str()));

    // After a restart the Menu no longer names its job; the reason still comes back.
    w.store
        .set_menu_status(&week, MenuStatus::Failed, None)
        .await
        .unwrap();
    let menu = menu::view(&w.store, &week).await.unwrap();
    assert_eq!(menu.error.as_deref(), Some(reason.as_str()));

    // A Menu that isn't failed has no reason.
    w.store
        .set_menu_status(&week, MenuStatus::Ready, None)
        .await
        .unwrap();
    assert_eq!(menu::view(&w.store, &week).await.unwrap().error, None);
}

#[tokio::test]
async fn a_failed_menu_with_no_job_left_says_so_in_words() {
    let fake = Fake::new();
    let w = writer(&fake).await;
    let week = this_week();
    w.store
        .set_menu_status(&week, MenuStatus::Failed, None)
        .await
        .unwrap();
    let menu = menu::view(&w.store, &week).await.unwrap();
    assert_eq!(menu.error.as_deref(), Some(menu::FAILED_WITHOUT_REASON));
}

#[tokio::test]
async fn a_read_menu_carries_labels_and_the_pick_for_me_order() {
    let fake = Fake::new();
    fake.answer(1, &six_cards());
    let w = writer(&fake).await;
    let week = this_week();
    let job = w.start_menu(&week).await.unwrap();
    assert_eq!(finish(&w.store, &job.id).await.status, JobStatus::Done);

    let menu = menu::view(&w.store, &week).await.unwrap();
    assert!(!menu.cards.is_empty());
    for card in &menu.cards {
        assert_eq!(card.label, menu::card_label(card, false), "{}", card.title);
    }
    // 25 minutes or less: quick.
    let salmon = menu
        .cards
        .iter()
        .find(|c| c.title == "Seared Salmon Rice Bowl")
        .unwrap();
    assert_eq!(salmon.label, Some(CardLabel::Quick));
    // Every card once; the Plan's first preference (every card here fits it) keeps display order.
    let ids: Vec<&str> = menu.cards.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(menu.suggested_picks, ids);
    assert_eq!(menu.error, None);
}

/// Compares `actual` with the committed snapshot `tests/snapshots/<name>` (`UPDATE_SNAPSHOTS=1` rewrites it).
fn snapshot(name: &str, actual: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(name);
    let actual = format!("{actual}\n");
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &actual).unwrap();
        return;
    }
    let committed = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed == actual,
        "{} is stale: run `UPDATE_SNAPSHOTS=1 cargo test -p hellofork-core --test it menu::`\n--- rendered:\n{actual}",
        path.display()
    );
}

#[test]
fn the_rendered_prompts_carry_diet_likes_and_dislikes() {
    let plan = tasteful_plan();
    snapshot("menu_cards.v4.txt", &menu::menu_prompt(&plan, 6));
    let draft: MenuDraft = serde_json::from_value(json!({"cards": [
        card("Honey Garlic Chicken", "chicken", 30),
        card("Black Bean Tacos", "black beans", 20),
    ]}))
    .unwrap();
    let cards = menu::cards_from_draft(draft, &plan, AgentKind::Claude, &Default::default());
    snapshot(
        "swap_card.v4.txt",
        &menu::swap_prompt(&plan, &cards[0], &cards),
    );
}

#[tokio::test]
async fn a_card_with_a_disliked_protein_is_retried_with_the_problem() {
    let fake = Fake::new();
    fake.answer(
        1,
        &json!({"cards": [
            card("Honey Garlic Chicken", "chicken", 30),
            card("Pork Carnitas Tacos", "pork", 35),
            card("Black Bean Tacos", "black beans", 20),
        ]})
        .to_string(),
    );
    fake.answer(
        2,
        &json!({"cards": [
            card("Honey Garlic Chicken", "chicken", 30),
            card("Chicken Tinga Tacos", "chicken", 35),
            card("Black Bean Tacos", "black beans", 20),
        ]})
        .to_string(),
    );
    let w = writer(&fake).await;
    w.store.save_plan(&tasteful_plan()).await.unwrap();
    // Two weeks out: the other tests use this week and the next.
    let week = weeks::shift(&this_week(), 2).unwrap();
    let job = w.start_menu(&week).await.unwrap();
    let done = finish(&w.store, &job.id).await;
    assert_eq!(done.status, JobStatus::Done, "{:?}", done.error);

    assert!(fake.prompt(1).contains(
        "Never serve what they dislike: cuisines: Indian; proteins: pork; dish types: salads."
    ));
    let retry = fake.prompt(2);
    assert!(retry.contains("Your previous answer could not be used: \"Pork Carnitas Tacos\" serves pork, which the person dislikes"));
    assert!(retry.contains("Pork Carnitas Tacos"), "the previous answer");
    let titles: Vec<String> = w
        .store
        .menu(&week)
        .await
        .unwrap()
        .cards
        .into_iter()
        .map(|c| c.title)
        .collect();
    assert_eq!(
        titles,
        [
            "Honey Garlic Chicken",
            "Black Bean Tacos",
            "Chicken Tinga Tacos"
        ],
        "the first answer's good cards stay, the retry's new one follows"
    );
}

#[tokio::test]
async fn a_swap_breaking_the_diet_is_retried_then_dropped() {
    let fake = Fake::new();
    fake.answer(1, &six_cards());
    // A vegetarian Plan's swap: shrimp twice, so nothing fits and the swap fails.
    let shrimp = json!({"cards": [card("Garlic Shrimp Skillet", "shrimp", 25)]}).to_string();
    fake.answer(2, &shrimp);
    fake.answer(3, &shrimp);
    let w = writer(&fake).await;
    // A week of its own: a running swap blocks Menu writes of its week in every test of this binary.
    let week = weeks::shift(&this_week(), 6).unwrap();
    let job = w.start_menu(&week).await.unwrap();
    finish(&w.store, &job.id).await;
    w.store
        .save_plan(&Plan {
            diet: Some(Diet::Vegetarian),
            ..plan()
        })
        .await
        .unwrap();
    let before = w.store.menu(&week).await.unwrap();
    let job = w.start_swap(&week, &before.cards[0].id).await.unwrap();
    let done = finish(&w.store, &job.id).await;
    assert_eq!(done.status, JobStatus::Failed);
    assert!(
        fake.prompt(2)
            .contains("the person is vegetarian: never meat, poultry, fish or seafood")
    );
    assert!(
        fake.prompt(3)
            .contains("serves shellfish, which a vegetarian plan never has")
    );
    assert_eq!(w.store.menu(&week).await.unwrap(), before);
}
