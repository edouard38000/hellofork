//! Recipes (ticket #9) against a fake Agent CLI (the script of `tests/common/mod.rs`): a full Recipe is
//! written, validated and stored; a bad answer is retried; a week's Recipes are written picked cards first;
//! `recipe.scale` takes 2 → 4 → 6 people in US units; `recipe.markCooked` is saved.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::time::Duration;

use hellofork_core::agent::{AgentRunner, Finder};
use hellofork_core::recipes;
use hellofork_core::types::*;
use hellofork_core::{Core, CoreConfig, ErrorCode, Store};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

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

    /// The answer for the n-th run (`None`: every run).
    fn answer(&self, n: Option<usize>, text: &str) {
        let name = n.map_or("out".to_string(), |n| format!("out.{n}"));
        std::fs::write(self.path().join(name), claude_out(text)).unwrap();
    }

    /// Every run waits before answering until [`Fake::release`].
    fn hold(&self) {
        std::fs::write(self.path().join("hold"), "").unwrap();
    }

    fn release(&self) {
        std::fs::remove_file(self.path().join("hold")).unwrap();
    }

    fn runs(&self) -> usize {
        (1..)
            .take_while(|n| self.path().join(format!("run.{n}")).exists())
            .count()
    }

    fn prompt(&self, n: usize) -> String {
        std::fs::read_to_string(self.path().join(format!("prompt.{n}"))).unwrap()
    }
}

/// Claude Code's stream-json for one answer.
fn claude_out(answer: &str) -> String {
    format!(
        "{}\n{}\n{}\n",
        json!({"type": "system", "subtype": "init", "tools": ["Read"]}),
        json!({"type": "assistant", "message": {"content": [{"type": "text", "text": answer}]}}),
        json!({"type": "result", "subtype": "success", "is_error": false, "result": answer}),
    )
}

fn fixture<T: DeserializeOwned>(name: &str) -> T {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../src/data/fixtures")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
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

const WEEK: &str = "2026-W49";
const CHICKEN: &str = "r_honey_garlic_chicken";

/// A store with the Plan, Claude as the Agent and the fixture Menu, every card waiting for its Recipe.
async fn store_with_cards(picks: &[&str]) -> Store {
    let store = Store::in_memory().await.unwrap();
    store.save_plan(&fixture("plan.json")).await.unwrap();
    store
        .update_settings(SettingsPatch {
            agent: Some(Some(AgentKind::Claude)),
            ..Default::default()
        })
        .await
        .unwrap();
    store.start_menu(WEEK, None).await.unwrap();
    let menu: Menu = fixture("menu.json");
    for c in menu.cards {
        let card = RecipeCard {
            cooked: false,
            recipe_status: RecipeStatus::Card,
            ..c
        };
        store.add_card(WEEK, &card).await.unwrap();
    }
    let picks: Vec<String> = picks.iter().map(|s| s.to_string()).collect();
    // A past week's picks can't change, so write them straight in through a later-week `today`.
    store
        .set_picks(
            WEEK,
            &picks,
            chrono::NaiveDate::from_ymd_opt(2026, 11, 30).unwrap(),
        )
        .await
        .unwrap();
    store
}

#[tokio::test]
async fn a_full_recipe_is_written_validated_and_stored() {
    let fake = Fake::new();
    // The Agent's calories differ a little from the card's 640 (the demo run's 620 vs 635).
    let mut draft = draft_json();
    draft["nutrition"]["energyKcal"] = json!(635.4);
    fake.answer(None, &draft.to_string());
    let store = store_with_cards(&[]).await;
    assert_eq!(store.recipe(CHICKEN).await.unwrap(), None);
    assert_eq!(
        store.card(WEEK, CHICKEN).await.unwrap().unwrap().calories,
        640
    );

    let job = recipes::write_now(&store, &fake.runner(), CHICKEN)
        .await
        .unwrap();
    assert_eq!(job.status, JobStatus::Done, "{job:?}");
    assert_eq!(job.kind, JobKind::Recipe);
    assert_eq!(job.recipe_id.as_deref(), Some(CHICKEN));
    assert_eq!(job.week.as_deref(), Some(WEEK));
    assert_eq!(store.job(&job.id).await.unwrap(), Some(job));
    assert_eq!(fake.runs(), 1);

    let recipe = store.recipe(CHICKEN).await.unwrap().expect("saved");
    let card = store.card(WEEK, CHICKEN).await.unwrap().unwrap();
    assert_eq!(card.recipe_status, RecipeStatus::Ready);
    assert_eq!(recipe.draft.title, card.title);
    // The card and its Recipe draw the same picture.
    assert_eq!(recipe.picture, card.picture);
    let chicken = &recipe.draft.ingredients[0];
    assert_eq!(chicken.name, "Boneless skinless chicken breasts");
    assert_eq!(
        recipe.ingredient_icons.get(&chicken.id).map(String::as_str),
        Some("chicken")
    );
    assert_eq!(recipe.origin, card.origin);
    assert_eq!(recipe.draft.ingredients.len(), 12);
    assert_eq!(recipe.draft.steps[0].index, 1);
    // Once written, the card shows the Recipe's calories, so the Menu and the recipe page agree.
    // Calories are HelloFork's own (ticket #105), worked out from the ingredients, not the Agent's.
    assert_eq!(card.calories, 706);
    assert_eq!(recipe.draft.nutrition.energy_kcal, 705.5);

    // The prompt carries the card, the Plan's avoid-lists and notes, and the JSON Schema.
    let prompt = fake.prompt(1);
    for want in [
        "Honey Garlic Chicken",
        "with Roasted Broccoli & Jasmine Rice",
        "peanuts",
        "mushrooms",
        "a little spicy",
        "for 2 servings",
        "\"baseServings\"",
        "Never write an ingredient's amount in a step",
    ] {
        assert!(prompt.contains(want), "prompt lacks {want}");
    }
}

#[tokio::test]
async fn an_answer_that_breaks_the_schema_is_retried() {
    let fake = Fake::new();
    let mut bad = draft_json();
    bad["difficulty"] = json!("impossible");
    fake.answer(Some(1), &bad.to_string());
    fake.answer(Some(2), &draft_json().to_string());
    let store = store_with_cards(&[]).await;

    let job = recipes::write_now(&store, &fake.runner(), CHICKEN)
        .await
        .unwrap();
    assert_eq!(job.status, JobStatus::Done, "{job:?}");
    assert_eq!(fake.runs(), 2);
    assert!(fake.prompt(2).contains("could not be used"));
    assert!(store.recipe(CHICKEN).await.unwrap().is_some());
}

#[tokio::test]
async fn a_recipe_with_an_avoided_allergen_is_retried_with_the_problem() {
    let fake = Fake::new();
    let mut bad = draft_json();
    // The Agent's own list says nothing of peanuts: the core's table finds them in the ingredient.
    bad["allergens"] = json!(["soy"]);
    bad["ingredients"][4]["name"] = json!("Roasted peanuts");
    bad["ingredients"][2]["name"] = json!("Cremini mushrooms");
    fake.answer(Some(1), &bad.to_string());
    fake.answer(Some(2), &draft_json().to_string());
    let store = store_with_cards(&[]).await;

    let job = recipes::write_now(&store, &fake.runner(), CHICKEN)
        .await
        .unwrap();
    assert_eq!(job.status, JobStatus::Done, "{job:?}");
    assert_eq!(fake.runs(), 2);
    let retry = fake.prompt(2);
    assert!(
        retry.contains("Roasted peanuts contains peanuts, which the cook never eats"),
        "{retry}"
    );
    assert!(retry.contains("Cremini mushrooms is on the cook's never-use list"));
}

/// Writing a Recipe needs no tool, and a person's own connectors can fill the Agent's context before it reads the
/// prompt: a Recipe and its retry run without any.
#[tokio::test]
async fn a_recipe_and_its_retry_run_without_the_persons_tools() {
    let fake = Fake::new();
    let mut bad = draft_json();
    bad["ingredients"][4]["name"] = json!("Roasted peanuts");
    fake.answer(Some(1), &bad.to_string());
    fake.answer(Some(2), &draft_json().to_string());
    let store = store_with_cards(&[]).await;

    let job = recipes::write_now(&store, &fake.runner(), CHICKEN)
        .await
        .unwrap();
    assert_eq!(job.status, JobStatus::Done, "{job:?}");
    assert_eq!(fake.runs(), 2);
    for run in 1..=2 {
        assert_no_tools(fake.path(), run);
    }
}

/// An avoided allergen the table finds still fails the draft once its one retry has it too (ticket #93).
#[tokio::test]
async fn an_avoided_allergen_found_by_the_table_fails_the_draft_after_its_retry() {
    let fake = Fake::new();
    let mut bad = draft_json();
    bad["allergens"] = json!([]);
    bad["ingredients"][4]["name"] = json!("Creamy peanut butter");
    bad["ingredients"][4]["contains"] = json!([]);
    fake.answer(None, &bad.to_string());
    let store = store_with_cards(&[]).await;

    let job = recipes::write_now(&store, &fake.runner(), CHICKEN)
        .await
        .unwrap();
    assert_eq!(job.status, JobStatus::Failed, "{job:?}");
    assert_eq!(fake.runs(), 2);
    let error = job.error.as_deref().unwrap();
    assert!(error.contains("after one retry"), "{error}");
    assert!(
        error.contains("Creamy peanut butter contains peanuts, which the cook never eats"),
        "{error}"
    );
    assert_eq!(store.recipe(CHICKEN).await.unwrap(), None);
}

/// The Agent's recipe-level list forgets wheat (from Soy sauce): the draft is accepted at once, wheat added, and
/// the old "recipe's allergens don't list it" retry is gone (ticket #93).
#[tokio::test]
async fn a_draft_missing_an_ingredients_allergen_is_accepted_with_it_added() {
    let fake = Fake::new();
    let mut bad = draft_json();
    assert_eq!(bad["ingredients"][5]["name"], json!("Soy sauce"));
    bad["allergens"] = json!(["soy"]);
    bad["ingredients"][5]["contains"] = json!(["soy"]);
    fake.answer(None, &bad.to_string());
    let store = store_with_cards(&[]).await;

    let job = recipes::write_now(&store, &fake.runner(), CHICKEN)
        .await
        .unwrap();
    assert_eq!(job.status, JobStatus::Done, "{job:?}");
    assert_eq!(fake.runs(), 1);
    let recipe = store.recipe(CHICKEN).await.unwrap().expect("saved");
    assert_eq!(recipe.draft.allergens, vec![Allergen::Soy, Allergen::Wheat]);
    assert_eq!(
        recipe.draft.ingredients[5].contains,
        vec![Allergen::Soy, Allergen::Wheat]
    );
    assert_eq!(
        recipe.draft.steps[1].title.as_deref(),
        Some("Cook the rice")
    );
}

/// Same ingredients, same allergens, whatever the Agent's lists say (ticket #93).
#[test]
fn two_drafts_with_different_agent_lists_get_identical_allergens() {
    let menu: Menu = fixture("menu.json");
    let card = menu.cards.into_iter().find(|c| c.id == CHICKEN).unwrap();
    let mut a: RecipeDraft = serde_json::from_value(draft_json()).unwrap();
    let mut b = a.clone();
    a.allergens = vec![];
    b.allergens = vec![Allergen::Fish, Allergen::Sesame, Allergen::Soy];
    // The Agent's per-ingredient lists differ too, on names the table knows.
    b.ingredients[0].contains = vec![Allergen::Milk];
    b.ingredients[5].contains = vec![];
    recipes::check_draft(&mut a, &card, None).unwrap();
    recipes::check_draft(&mut b, &card, None).unwrap();
    assert_eq!(a.allergens, vec![Allergen::Soy, Allergen::Wheat]);
    assert_eq!(a.allergens, b.allergens);
    assert_eq!(a.ingredients, b.ingredients);
}

#[test]
fn the_prompt_asks_for_step_titles_and_each_ingredients_allergens() {
    let card: Menu = fixture("menu.json");
    let card = card.cards.into_iter().find(|c| c.id == CHICKEN).unwrap();
    let prompt = recipes::prompt_for(&card, None);
    assert_eq!(recipes::RECIPE_PROMPT.version, 5);
    for want in [
        "short `title` of two to five words",
        "`contains` lists the major US allergens that ingredient itself contains",
        "`allergens`: always []. The app works out the recipe's allergens from its ingredients.",
    ] {
        assert!(prompt.contains(want), "prompt lacks {want}");
    }
    assert!(!prompt.contains("must also be in `allergens`"));
}

#[test]
fn step_titles_are_tidied_and_repeated_allergens_dropped() {
    let mut draft: RecipeDraft = serde_json::from_value(draft_json()).unwrap();
    draft.steps[0].title = Some("  Prep the aromatics ".into());
    draft.steps[1].title = Some("   ".into());
    draft.ingredients[5].contains = vec![Allergen::Soy, Allergen::Wheat, Allergen::Soy];
    let menu: Menu = fixture("menu.json");
    let card = menu.cards.into_iter().find(|c| c.id == CHICKEN).unwrap();
    recipes::check_draft(&mut draft, &card, None).unwrap();
    assert_eq!(draft.steps[0].title.as_deref(), Some("Prep the aromatics"));
    assert_eq!(draft.steps[1].title, None);
    assert_eq!(
        draft.ingredients[5].contains,
        vec![Allergen::Soy, Allergen::Wheat]
    );
}

/// A food on the never-use list is caught however the two are written: one or many, with or without accents, either
/// way round. A food whose name only sits inside a longer word is another food.
#[test]
fn the_never_use_list_catches_plurals_and_accents_both_ways() {
    let menu: Menu = fixture("menu.json");
    let card = menu.cards.into_iter().find(|c| c.id == CHICKEN).unwrap();
    let refused = |avoid: &str, ingredient: &str| {
        let mut plan: Plan = fixture("plan.json");
        plan.avoid_allergens = vec![];
        plan.avoid_ingredients = vec![avoid.into()];
        let mut draft: RecipeDraft = serde_json::from_value(draft_json()).unwrap();
        draft.ingredients.truncate(1);
        draft.ingredients[0].name = ingredient.into();
        let checked = recipes::check_draft(&mut draft, &card, Some(&plan));
        if let Err(problem) = &checked {
            let want = format!("{ingredient} is on the cook's never-use list ({avoid})");
            assert_eq!(problem, &want);
        }
        checked.is_err()
    };
    let never_use = [
        ("tomato", "Cherry tomatoes"),
        ("tomatoes", "Tomato paste"),
        ("potato", "Yukon Gold potatoes"),
        ("potatoes", "Sweet potato"),
        ("jalapeno", "Jalapeño"),
        ("jalapeño", "Pickled jalapenos"),
        ("JALAPEÑOS", "Diced jalapeno"),
        // An accent typed as its own character, as some keyboards and web pages do.
        ("jalapeno", "Jalapen\u{303}o"),
        ("bay leaf", "Bay leaves"),
        ("bay leaves", "Bay leaf"),
        ("anchovy", "Anchovies in oil"),
        ("anchovies", "Anchovy paste"),
        ("creme fraiche", "Crème fraîche"),
        ("crème fraîche", "Creme fraiche"),
        ("peaches", "Peach preserves"),
        ("cookies", "Cookie crumbs"),
        ("cookie", "Chocolate cookies"),
        ("pie crusts", "Pie crust"),
        ("mushroom", "Cremini mushrooms"),
        ("No mushrooms", "Cremini mushroom"),
        ("pork", "Ground pork"),
        ("арахис", "Арахис"),
    ];
    let got_through: Vec<_> = never_use.iter().filter(|(a, i)| !refused(a, i)).collect();
    assert!(got_through.is_empty(), "not caught: {got_through:?}");
    let another_food = [
        ("egg", "Eggplant"),
        ("ham", "Graham crackers"),
        ("nut", "Nutmeg"),
        ("peanuts", "Pine nuts"),
        ("corn", "Black peppercorns"),
        ("oat", "Goat cheese"),
        ("rice", "Licorice"),
        ("bay leaf", "Loose leaf lettuce"),
        ("no", "Nori"),
        ("", "Salt"),
    ];
    let wrongly: Vec<_> = another_food.iter().filter(|(a, i)| refused(a, i)).collect();
    assert!(wrongly.is_empty(), "refused for nothing: {wrongly:?}");
}

/// A Plan without wheat takes gluten-free spaghetti, and still refuses ordinary spaghetti.
#[test]
fn a_free_from_product_passes_the_plans_allergens() {
    let menu: Menu = fixture("menu.json");
    let card = menu.cards.into_iter().find(|c| c.id == CHICKEN).unwrap();
    let mut plan: Plan = fixture("plan.json");
    plan.avoid_allergens = vec![Allergen::Wheat];
    plan.avoid_ingredients = vec![];
    let checked = |ingredient: &str| {
        let mut draft: RecipeDraft = serde_json::from_value(draft_json()).unwrap();
        draft.ingredients.truncate(1);
        draft.ingredients[0].name = ingredient.into();
        recipes::check_draft(&mut draft, &card, Some(&plan))
    };
    assert_eq!(checked("Gluten-free spaghetti"), Ok(()));
    assert_eq!(
        checked("Spaghetti"),
        Err("Spaghetti contains wheat, which the cook never eats".into())
    );
}

/// A Recipe saved before ticket #59 has no step titles and no `contains`: it parses with no titles and empty
/// lists, loads from the store with the core's allergens (ticket #93), and still passes the draft check.
#[tokio::test]
async fn an_old_recipe_without_titles_or_contains_loads_with_derived_allergens() {
    let mut old: Value = fixture::<Vec<Value>>("recipes.json").remove(0);
    for ing in old["ingredients"].as_array_mut().unwrap() {
        ing.as_object_mut().unwrap().remove("contains");
    }
    old["allergens"] = json!([]);
    for step in old["steps"].as_array_mut().unwrap() {
        step.as_object_mut().unwrap().remove("title");
    }
    let recipe: Recipe = serde_json::from_value(old.clone()).expect("an old Recipe loads");
    assert!(
        recipe
            .draft
            .ingredients
            .iter()
            .all(|i| i.contains.is_empty())
    );
    assert!(recipe.draft.steps.iter().all(|s| s.title.is_none()));
    let new: Recipe = fixture::<Vec<Recipe>>("recipes.json").remove(0);
    assert_eq!(recipe.draft.title, new.draft.title);
    assert_eq!(recipe.draft.ingredients.len(), new.draft.ingredients.len());
    assert_eq!(recipe.draft.steps[2].text, new.draft.steps[2].text);
    assert!(recipe.draft.allergens.is_empty());

    // Read back from a database row written before the change: the core decides the allergens on the way out.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hellofork.db");
    let store = Store::open_file(&path).await.unwrap();
    store.save_recipe(&new).await.unwrap();
    let raw = sqlx::SqlitePool::connect(&format!("sqlite://{}", path.display()))
        .await
        .unwrap();
    sqlx::query("UPDATE recipes SET body = ? WHERE id = ?")
        .bind(old.to_string())
        .bind(CHICKEN)
        .execute(&raw)
        .await
        .unwrap();
    raw.close().await;
    let loaded = store.recipe(CHICKEN).await.unwrap().expect("saved");
    assert_eq!(loaded.draft.allergens, vec![Allergen::Soy, Allergen::Wheat]);
    assert_eq!(loaded.draft.allergens, new.draft.allergens);
    assert_eq!(
        loaded.draft.ingredients[5].contains,
        vec![Allergen::Soy, Allergen::Wheat]
    );
    assert_eq!(store.recipes().await.unwrap(), vec![loaded.clone()]);
    let mut draft = loaded.draft.clone();
    let menu: Menu = fixture("menu.json");
    let card = menu.cards.into_iter().find(|c| c.id == CHICKEN).unwrap();
    recipes::check_draft(&mut draft, &card, None).unwrap();
}

#[tokio::test]
async fn a_recipe_still_bad_after_the_retry_fails_the_job() {
    let fake = Fake::new();
    fake.answer(None, "Sorry, I can't write that.");
    let store = store_with_cards(&[]).await;

    let job = recipes::write_now(&store, &fake.runner(), CHICKEN)
        .await
        .unwrap();
    assert_eq!(job.status, JobStatus::Failed);
    assert!(job.error.as_deref().unwrap().contains("after one retry"));
    assert_eq!(fake.runs(), 2);
    assert_eq!(store.recipe(CHICKEN).await.unwrap(), None);
    let card = store.card(WEEK, CHICKEN).await.unwrap().unwrap();
    assert_eq!(card.recipe_status, RecipeStatus::Failed);
}

#[tokio::test]
async fn recipe_write_runs_in_the_background_and_get_answers_null_until_saved() {
    let fake = Fake::new();
    fake.answer(None, &draft_json().to_string());
    // The Agent holds its answer until released, so the first Job is surely still running at the second ask.
    fake.hold();
    let store = store_with_cards(&[]).await;

    let job = recipes::start(&store, fake.runner(), CHICKEN)
        .await
        .unwrap();
    assert!(matches!(job.status, JobStatus::Queued | JobStatus::Writing));
    // The same card asked again while it is written gets the running Job.
    let again = recipes::start(&store, fake.runner(), CHICKEN)
        .await
        .unwrap();
    assert_eq!(again.id, job.id);
    // Nothing is saved while the Agent is still writing.
    assert_eq!(store.recipe(CHICKEN).await.unwrap(), None);
    fake.release();

    let mut done = None;
    for _ in 0..200 {
        let j = store.job(&job.id).await.unwrap().unwrap();
        if j.status == JobStatus::Done {
            done = Some(j);
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(done.is_some(), "the job never finished");
    assert_eq!(fake.runs(), 1);
    assert!(store.recipe(CHICKEN).await.unwrap().is_some());
}

#[tokio::test]
async fn a_week_is_written_picked_cards_first() {
    let fake = Fake::new();
    fake.answer(None, &draft_json().to_string());
    let store = store_with_cards(&["r_lemon_butter_salmon", "r_sweet_potato_tacos"]).await;

    assert_eq!(
        recipes::queue(&store, WEEK).await.unwrap(),
        [
            "r_lemon_butter_salmon",
            "r_sweet_potato_tacos",
            "r_honey_garlic_chicken",
            "r_steak_fajita_bowls"
        ]
    );
    let jobs = recipes::write_week(&store, &fake.runner(), WEEK)
        .await
        .unwrap();
    assert_eq!(jobs.len(), 4);
    assert!(jobs.iter().all(|j| j.status == JobStatus::Done));
    assert!(fake.prompt(1).contains("Lemon Butter Salmon"));
    assert!(fake.prompt(2).contains("Sweet Potato"));
    // Each Recipe keeps its own card's title, whatever the Agent called it.
    let salmon = store
        .recipe("r_lemon_butter_salmon")
        .await
        .unwrap()
        .unwrap();
    assert!(salmon.draft.title.contains("Salmon"));
    // Nothing left to write.
    assert!(recipes::queue(&store, WEEK).await.unwrap().is_empty());
}

fn core(dir: &Path) -> Core {
    Core::new(CoreConfig::new(dir.to_path_buf()))
}

type Names = &'static [&'static str];

/// `recipe.get`'s `warnings` for a Recipe with these ingredients, once the Plan avoids `allergens` and `never`.
async fn warnings(core: &Core, allergens: &[Allergen], never: Names, ingredients: Names) -> Value {
    let store = core.store().await.unwrap();
    let mut plan: Plan = fixture("plan.json");
    plan.avoid_allergens = allergens.to_vec();
    plan.avoid_ingredients = never.iter().map(|f| f.to_string()).collect();
    store.save_plan(&plan).await.unwrap();
    let mut recipe: Recipe = fixture::<Vec<Recipe>>("recipes.json").remove(0);
    let any = recipe.draft.ingredients[0].clone();
    recipe.draft.ingredients = ingredients
        .iter()
        .enumerate()
        .map(|(i, name)| Ingredient {
            id: format!("i{i}"),
            name: name.to_string(),
            ..any.clone()
        })
        .collect();
    store.save_recipe(&recipe).await.unwrap();
    let mut got = core
        .call("recipe.get", json!({ "id": recipe.id }))
        .await
        .unwrap();
    got["warnings"].take()
}

/// Any Recipe says what it contains that the Plan avoids now: the allergens, then the ingredients on the never-use
/// list. Nothing to say, no `warnings`.
#[tokio::test]
async fn a_recipe_says_what_it_contains_that_the_person_avoids() {
    use Allergen::{Eggs, Milk, Peanuts};
    let dir = tempfile::tempdir().unwrap();
    let core = core(dir.path());
    let says: [(&[Allergen], Names, Names, &str); 7] = [
        (
            &[Milk],
            &[],
            &["Rice", "Butter"],
            "Contains milk, which you avoid.",
        ),
        (
            &[Milk, Eggs],
            &[],
            &["Butter", "Eggs"],
            "Contains eggs and milk, which you avoid.",
        ),
        (
            &[Milk, Eggs],
            &["Cilantro"],
            &["Butter", "Eggs", "Fresh cilantro"],
            "Contains eggs, milk and fresh cilantro, which you avoid.",
        ),
        (
            &[],
            &["no mushroom"],
            &["Cremini mushrooms"],
            "Contains cremini mushrooms, which you avoid.",
        ),
        // Every ingredient that has it, not only the first.
        (
            &[],
            &["onions"],
            &["Red onion", "Onion powder"],
            "Contains red onion and onion powder, which you avoid.",
        ),
        // Said once.
        (
            &[Peanuts],
            &["peanut", "peanuts"],
            &["Peanuts", "Garlic", "Peanuts"],
            "Contains peanuts, which you avoid.",
        ),
        // A name the app matched for nothing is said as it is, never as "Contains gluten".
        (
            &[],
            &["gluten"],
            &["Gluten-free pasta"],
            "Contains gluten-free pasta, which you avoid.",
        ),
    ];
    for (allergens, never, ingredients, line) in says {
        let got = warnings(&core, allergens, never, ingredients).await;
        assert_eq!(got, json!([line]), "{ingredients:?}");
    }
    let silent: [(&[Allergen], Names, Names); 3] = [
        (&[Milk], &["pork"], &["Rice", "Soy sauce"]),
        (&[], &[], &["Butter"]),
        (&[Eggs], &["egg"], &["Eggplant"]),
    ];
    for (allergens, never, ingredients) in silent {
        let got = warnings(&core, allergens, never, ingredients).await;
        assert_eq!(got, Value::Null, "{ingredients:?}");
    }
}

/// "Gluten-free spaghetti" has no wheat for the app, but it can be made with wheat starch: someone who avoids wheat is
/// told to check the label, and nobody else is.
#[tokio::test]
async fn someone_who_avoids_wheat_is_told_to_check_a_gluten_free_label() {
    use Allergen::{Milk, Soy, Wheat};
    const LABEL: &str = "Gluten-free products can still contain wheat starch. Check the label if you are allergic to wheat.";
    const WHEAT: &str = "Contains wheat, which you avoid.";
    let dir = tempfile::tempdir().unwrap();
    let core = core(dir.path());
    let cases: [(&[Allergen], Names, Names); 9] = [
        (&[Wheat], &["Rice", "Gluten-free spaghetti"], &[LABEL]),
        (&[Wheat], &["Gluten-free soy sauce"], &[LABEL]),
        // Said once, and after what the Recipe does contain.
        (
            &[Wheat],
            &["Gluten-free flour", "Gluten-free bread", "Flour tortillas"],
            &[WHEAT, LABEL],
        ),
        // The claim cleared nothing: the wheat is still flagged, or there was none.
        (&[Wheat], &["Spaghetti"], &[WHEAT]),
        (&[Wheat], &["Spaghetti, gluten-free"], &[WHEAT]),
        (&[Wheat], &["Gluten-free tamari", "Vegan butter"], &[]),
        // Nobody else.
        (&[Milk, Soy], &["Gluten-free spaghetti"], &[]),
        (&[], &["Gluten-free spaghetti"], &[]),
        (
            &[Soy],
            &["Gluten-free soy sauce"],
            &["Contains soy, which you avoid."],
        ),
    ];
    for (allergens, ingredients, lines) in cases {
        let got = warnings(&core, allergens, &[], ingredients).await;
        let lines = if lines.is_empty() {
            Value::Null
        } else {
            json!(lines)
        };
        assert_eq!(got, lines, "{allergens:?} {ingredients:?}");
    }
}

/// "12 oz", "1.5 lb" for an ingredient of the scaled Recipe.
fn amount(r: &Value, name: &str) -> String {
    let ing = r["ingredients"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["name"] == name)
        .unwrap_or_else(|| panic!("no {name}"));
    format!("{} {}", ing["amount"], ing["unit"].as_str().unwrap())
}

#[tokio::test]
async fn scale_takes_two_to_four_to_six_people_in_us_units() {
    let dir = tempfile::tempdir().unwrap();
    let core = core(dir.path());
    let recipe: Recipe = fixture::<Vec<Recipe>>("recipes.json").remove(0);
    core.store()
        .await
        .unwrap()
        .save_recipe(&recipe)
        .await
        .unwrap();

    let scale = |people: u8| {
        let core = &core;
        async move {
            core.call("recipe.scale", json!({"id": CHICKEN, "people": people}))
                .await
                .unwrap()
        }
    };
    let two = scale(2).await;
    let four = scale(4).await;
    let three = scale(3).await;
    let six = scale(6).await;
    assert_eq!(four["people"], 4);
    assert_eq!(four["factor"], 2.0);
    assert_eq!(four["baseServings"], 2);

    let rows = [
        // ingredient, 2, 3, 4, 6 people
        (
            "Boneless skinless chicken breasts",
            // 18 oz is past a pound: the unit ladder reads it in pounds (ticket 17, B2).
            ["12 oz", "1.25 lb", "1.5 lb", "2.25 lb"],
        ),
        ("Jasmine rice", ["0.75 cup", "1 cup", "1.5 cup", "2.25 cup"]),
        ("Broccoli florets", ["8 oz", "12 oz", "1 lb", "1.5 lb"]),
        ("Garlic", ["3 clove", "5 clove", "6 clove", "9 clove"]),
        // Never back down from cups to tbsp as servings go up (B2): 6 tbsp reads ⅓ cup.
        ("Honey", ["2 tbsp", "3 tbsp", "0.25 cup", "0.33 cup"]),
        ("Rice vinegar", ["1 tbsp", "1.5 tbsp", "2 tbsp", "3 tbsp"]),
        ("Scallions", ["2 count", "3 count", "4 count", "6 count"]),
        ("Cornstarch", ["1 tsp", "1.5 tsp", "2 tsp", "1 tbsp"]),
        (
            "Salt",
            [
                "null to_taste",
                "null to_taste",
                "null to_taste",
                "null to_taste",
            ],
        ),
    ];
    for (name, want) in rows {
        let got = [&two, &three, &four, &six].map(|r| amount(r, name).replace(".0 ", " "));
        assert_eq!(got, want.map(String::from), "{name}");
    }
    // Amounts written in the steps scale with the list, in kitchen fractions; times and temperatures stay.
    let step = |r: &Value, i: usize| r["steps"][i]["text"].as_str().unwrap().to_string();
    assert!(step(&two, 1).contains("1¼ cups water"), "{}", step(&two, 1));
    assert!(
        step(&four, 1).contains("2½ cups water"),
        "{}",
        step(&four, 1)
    );
    assert!(step(&four, 1).contains("15 minutes"), "{}", step(&four, 1));
    assert!(step(&four, 2).contains("425°F"), "{}", step(&four, 2));
    assert!(step(&four, 3).contains("¼ cup water"), "{}", step(&four, 3));
    assert!(
        step(&three, 3).contains("3 tbsp water"),
        "{}",
        step(&three, 3)
    );

    // Scaling never touches the stored base amounts.
    assert_eq!(
        core.call("recipe.get", json!({"id": CHICKEN}))
            .await
            .unwrap()["ingredients"][0]["amount"],
        12.0
    );

    let err = core
        .call("recipe.scale", json!({"id": CHICKEN, "people": 5}))
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
    let err = core
        .call("recipe.scale", json!({"id": "r_nope", "people": 4}))
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
}

#[tokio::test]
async fn mark_cooked_is_saved() {
    let dir = tempfile::tempdir().unwrap();
    let core = core(dir.path());
    let store = core.store().await.unwrap();
    store.start_menu(WEEK, None).await.unwrap();
    let menu: Menu = fixture("menu.json");
    store
        .add_card(
            WEEK,
            &RecipeCard {
                cooked: false,
                ..menu.cards[0].clone()
            },
        )
        .await
        .unwrap();

    let card = core
        .call(
            "recipe.markCooked",
            json!({"id": CHICKEN, "week": WEEK, "cooked": true}),
        )
        .await
        .unwrap();
    assert_eq!(card["cooked"], true);
    assert!(store.card(WEEK, CHICKEN).await.unwrap().unwrap().cooked);
    let card = core
        .call(
            "recipe.markCooked",
            json!({"id": CHICKEN, "week": WEEK, "cooked": false}),
        )
        .await
        .unwrap();
    assert_eq!(card["cooked"], false);
}

#[tokio::test]
async fn recipe_write_needs_an_agent_and_a_card() {
    let dir = tempfile::tempdir().unwrap();
    let core = core(dir.path());
    let err = core
        .call("recipe.write", json!({"id": CHICKEN}))
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
    core.call("settings.update", json!({"patch": {"agent": "claude"}}))
        .await
        .unwrap();
    let err = core
        .call("recipe.write", json!({"id": "r_nope"}))
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
}

#[tokio::test]
async fn a_failed_rewrite_keeps_the_saved_recipe_ready() {
    let fake = Fake::new();
    fake.answer(None, "No.");
    let store = store_with_cards(&[]).await;
    let recipe: Recipe = fixture::<Vec<Recipe>>("recipes.json").remove(0);
    store.save_recipe(&recipe).await.unwrap();

    let job = recipes::write_now(&store, &fake.runner(), CHICKEN)
        .await
        .unwrap();
    assert_eq!(job.status, JobStatus::Failed);
    let card = store.card(WEEK, CHICKEN).await.unwrap().unwrap();
    assert_eq!(card.recipe_status, RecipeStatus::Ready);
    assert_eq!(store.recipe(CHICKEN).await.unwrap(), Some(recipe));
}
