//! Demo mode (ticket #94): the bundled demo recipe set and the Demo Agent's answers. The set passes the same
//! recipe checks as an Agent's drafts, scales, and keeps Fill List = Box − Pantry; the Demo Menu follows the Plan
//! and is the same twice; a swap brings the next unused recipe; avoid-lists that leave too few recipes give a
//! smaller Menu that says so; Demo never reaches Instacart; switching to a real Agent keeps the Plan and Pantry.
//! No network (pictures are drawn locally) and no Agent CLI: the runner's finder looks in an empty folder.
#![cfg(unix)]

use std::collections::HashSet;
use std::path::PathBuf;

use hellofork_core::agent::{AgentRunner, Finder, demo};
use hellofork_core::menu::{self, MenuWriter};
use hellofork_core::recipes::{self, check_draft, scale_recipe};
use hellofork_core::shopping::{BoxMarks, DEFAULT_STAPLES, build_box};
use hellofork_core::types::*;
use hellofork_core::{Core, CoreConfig, ErrorCode, Store, weeks};
use serde_json::{Value, json};

use crate::common::jobs::{finish, finish_and_settle};
use crate::fill_list_covers_the_box::assert_covers;

/// No Agent CLI anywhere: the finder looks only in an empty folder.
fn no_agents() -> (tempfile::TempDir, AgentRunner) {
    let dir = tempfile::tempdir().unwrap();
    let runner = AgentRunner::with_finder(Finder::with_dirs(vec![dir.path().to_path_buf()]));
    (dir, runner)
}

/// The biggest Plan: 6 recipes a week, so 18 cards.
fn plan() -> Plan {
    Plan {
        preferences: vec![Preference::QuickAndEasy, Preference::Veggie],
        people: 4,
        recipes_per_week: 6,
        avoid_allergens: vec![],
        avoid_ingredients: vec![],
        notes: String::new(),
        diet: None,
        tastes: Tastes::default(),
        goals: vec![],
        nutrition_goals: vec![],
    }
}

fn recipe(draft: &RecipeDraft) -> Recipe {
    Recipe {
        id: menu::recipe_id(&draft.title),
        draft: draft.clone(),
        picture: DishPicture::default(),
        ingredient_icons: Default::default(),
        warnings: vec![],
        origin: Origin::Agent {
            agent: AgentKind::Demo,
        },
        created_at: "2026-12-01T00:00:00Z".into(),
    }
}

fn titles(menu: &Menu) -> Vec<String> {
    menu.cards.iter().map(|c| c.title.clone()).collect()
}

async fn demo_writer(plan: &Plan) -> (tempfile::TempDir, MenuWriter) {
    let store = Store::in_memory().await.unwrap();
    store.save_plan(plan).await.unwrap();
    store
        .update_settings(SettingsPatch {
            agent: Some(Some(AgentKind::Demo)),
            ..Default::default()
        })
        .await
        .unwrap();
    let (dir, runner) = no_agents();
    let w = MenuWriter {
        store,
        runner,
        agent: AgentKind::Demo,
    };
    (dir, w)
}

async fn write_menu(w: &MenuWriter, week: &str) -> Menu {
    let job = w.start_menu(week).await.unwrap();
    // Every caller writes again next (a Plan, a Menu, a swap): wait for the week's Recipes too.
    let done = finish_and_settle(&w.store, &job.id).await;
    assert_eq!(done.status, JobStatus::Done, "{:?}", done.error);
    menu::annotate(&w.store, w.store.menu(week).await.unwrap())
        .await
        .unwrap()
}

/// The core's title key: lowercase words, single spaces ("Sticky Tempeh & Rice" → "sticky tempeh rice").
fn norm(s: &str) -> String {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn this_week() -> String {
    weeks::week_id(weeks::today())
}

// ---------------------------------------------------------------- the recipe set

#[test]
fn the_demo_set_is_original_two_serving_recipes_that_pass_the_recipe_checks() {
    let set = demo::recipes();
    assert!(set.len() >= 18, "one full Menu at the biggest Plan");
    let titles: HashSet<&str> = set.iter().map(|r| r.title.as_str()).collect();
    assert_eq!(titles.len(), set.len(), "no title twice");
    for r in set {
        assert_eq!(r.base_servings, 2, "{}", r.title);
        assert!(r.steps.iter().all(|s| s.title.is_some()), "{}", r.title);
        assert!(
            r.steps.iter().all(|s| !s.ingredient_ids.is_empty()),
            "{}: each step names its ingredients",
            r.title
        );
        let lower = format!("{} {} {}", r.title, r.subtitle, r.description).to_lowercase();
        assert!(!lower.contains("the meal-kit service"), "{}", r.title);
        // Its card, as the Menu stores it, and the Recipe check an Agent's draft goes through.
        let card = menu::cards_from_draft(
            MenuDraft {
                cards: vec![demo::card_draft(r)],
            },
            &plan(),
            AgentKind::Demo,
            &HashSet::new(),
        )
        .pop()
        .unwrap_or_else(|| panic!("{}: no card", r.title));
        let mut checked = r.clone();
        check_draft(&mut checked, &card, None).unwrap_or_else(|e| panic!("{}: {e}", r.title));
        // check_draft derives allergens from the ingredient names (ticket #93): the set already holds them. It
        // also works out the nutrition (ticket #105), the same computation as for an Agent's recipe.
        let mut want = r.clone();
        hellofork_core::nutrition::derive(&mut want);
        assert_eq!(checked, want, "{}: the check changes nothing else", r.title);
        assert!(card.calories > 0, "{}", r.title);
        // Every allergen is carried by an ingredient that contains it.
        let carried: HashSet<Allergen> = r
            .ingredients
            .iter()
            .flat_map(|i| i.contains.clone())
            .collect();
        assert_eq!(
            carried,
            r.allergens.iter().copied().collect::<HashSet<_>>(),
            "{}: allergens",
            r.title
        );
    }
}

#[test]
fn demo_recipes_scale_for_2_3_4_and_6() {
    for r in demo::recipes() {
        let recipe = recipe(r);
        for people in [2u8, 3, 4, 6] {
            let scaled = scale_recipe(&recipe, people);
            assert_eq!(scaled.factor, f64::from(people) / 2.0, "{}", r.title);
            let ings = &scaled.recipe.draft.ingredients;
            assert_eq!(ings.len(), r.ingredients.len(), "{}", r.title);
            for (s, i) in ings.iter().zip(&r.ingredients) {
                match (i.unit, i.amount, s.amount) {
                    (Unit::ToTaste, None, None) => {}
                    (_, Some(a), Some(b)) => {
                        assert!(b.is_finite() && b > 0.0, "{}: {}", r.title, i.name);
                        if s.unit == i.unit {
                            let want = a * scaled.factor;
                            // Kitchen rounding: whole items round up (1.5 cloves → 2), the rest stay within a
                            // quarter of the unit or 15 %.
                            let whole = matches!(i.unit, Unit::Count | Unit::Clove | Unit::Can);
                            assert!(
                                if whole {
                                    b >= want - 0.25 && b - want < 1.0
                                } else {
                                    (b - want).abs() <= 0.25_f64.max(want * 0.15)
                                },
                                "{} for {people}: {} {a} → {b}",
                                r.title,
                                i.name
                            );
                        }
                        if people == 2 {
                            assert_eq!((s.amount, s.unit), (i.amount, i.unit), "{}", r.title);
                        }
                    }
                    other => panic!("{}: {} scaled to {other:?}", r.title, i.name),
                }
            }
        }
    }
}

#[test]
fn fill_list_is_the_box_minus_pantry_with_the_demo_recipes() {
    let all: Vec<Recipe> = demo::recipes().iter().map(recipe).collect();
    for people in [2u8, 3, 4, 6] {
        let b = build_box("2026-W49".into(), people, &all, &[], &BoxMarks::default());
        assert_covers(&b, &format!("all demo recipes, {people} people"));
        // Salt, pepper and the oils stay in the Pantry.
        for name in ["Salt", "Black pepper", "Olive oil", "Vegetable oil"] {
            let line = b.lines.iter().find(|l| l.name == name);
            assert!(line.is_some_and(|l| l.pantry), "{name}: {line:?}");
        }
    }
    let staples: Vec<String> = DEFAULT_STAPLES.iter().map(|s| s.to_string()).collect();
    for pair in all.chunks(3) {
        let b = build_box("2026-W49".into(), 4, pair, &staples, &BoxMarks::default());
        assert_covers(
            &b,
            &format!("{} with the default staples", pair[0].draft.title),
        );
    }
}

// ---------------------------------------------------------------- the Demo Agent's answers

#[test]
fn the_demo_menu_follows_the_plan_and_is_the_same_twice() {
    let plan = plan();
    assert_eq!(menu::card_count(&plan), 18);
    let first = demo::menu(&plan, 18, &HashSet::new());
    let second = demo::menu(&plan, 18, &HashSet::new());
    assert_eq!(first, second, "the same Plan, the same Menu");
    assert_eq!(first.cards.len(), 18, "a full Menu at the biggest Plan");
    // The first preference leads: quick and easy cards come first.
    let quick = demo::recipes()
        .iter()
        .filter(|r| r.preferences.contains(&Preference::QuickAndEasy))
        .count();
    assert!(quick > 0);
    assert!(
        first.cards[..quick]
            .iter()
            .all(|c| c.preferences.contains(&Preference::QuickAndEasy)),
        "{:?}",
        first.cards.iter().map(|c| &c.title).collect::<Vec<_>>()
    );

    // A vegetarian Plan gets no meat or fish.
    let veggie = Plan {
        diet: Some(Diet::Vegetarian),
        ..plan.clone()
    };
    let menu = demo::menu(&veggie, 18, &HashSet::new());
    assert!(!menu.cards.is_empty());
    for c in &menu.cards {
        assert!(
            c.preferences.contains(&Preference::Veggie),
            "{} on a vegetarian Menu",
            c.title
        );
    }
    // Avoid-lists: no card with peanuts, nor with mushrooms.
    let avoiding = Plan {
        avoid_allergens: vec![Allergen::Peanuts],
        avoid_ingredients: vec!["mushrooms".into()],
        ..plan.clone()
    };
    let menu = demo::menu(&avoiding, 18, &HashSet::new());
    assert_eq!(menu.cards.len(), 18, "a usable Menu with the avoid-lists");
    for c in &menu.cards {
        let r = demo::recipes().iter().find(|r| r.title == c.title).unwrap();
        assert!(!r.allergens.contains(&Allergen::Peanuts), "{}", r.title);
        assert!(
            r.ingredients
                .iter()
                .all(|i| !i.name.to_lowercase().contains("mushroom")),
            "{}",
            r.title
        );
    }
}

/// No Agent reads the never-use list in Demo mode: the core's own check is the only one. The demo recipes write
/// these foods as "Cherry tomatoes", "Yukon Gold potatoes" and "Jalapeño".
#[test]
fn a_demo_menu_never_brings_a_food_on_the_never_use_list() {
    let mut served = Vec::new();
    for (avoid, written) in [
        ("tomato", "tomato"),
        ("potato", "potato"),
        ("jalapeno", "jalape"),
    ] {
        let plan = Plan {
            avoid_ingredients: vec![avoid.into()],
            ..plan()
        };
        let menu = demo::menu(&plan, 18, &HashSet::new());
        assert!(!menu.cards.is_empty(), "never use {avoid}: no Menu at all");
        let has_it = |r: &&RecipeDraft| {
            r.ingredients
                .iter()
                .any(|i| i.name.to_lowercase().contains(written))
        };
        assert!(demo::recipes().iter().any(|r| has_it(&r)), "{avoid}");
        for r in demo::recipes().iter().filter(has_it) {
            if menu.cards.iter().any(|c| c.title == r.title) {
                served.push((avoid, &r.title));
            }
        }
    }
    assert!(served.is_empty(), "on the Menu anyway: {served:?}");
}

#[tokio::test]
async fn a_demo_menu_and_swap_go_through_the_menu_writer_without_an_agent() {
    let plan = plan();
    let (_dir, w) = demo_writer(&plan).await;
    // Its own week: running swaps are tracked per week for the whole process, so a swap here would refuse
    // another test's Menu on this week ("still swapping a recipe").
    let week = weeks::shift(&this_week(), 8).unwrap();
    let menu = write_menu(&w, &week).await;
    assert_eq!(menu.status, MenuStatus::Ready);
    assert_eq!(menu.cards.len(), 18);
    assert_eq!(menu.note, None, "a full Menu needs no note");
    // A stricter Plan saved after the Menu doesn't make the full Menu on screen read as short.
    let stricter = Plan {
        diet: Some(Diet::Vegetarian),
        avoid_allergens: vec![Allergen::Milk, Allergen::Wheat, Allergen::Soy],
        ..plan.clone()
    };
    w.store.save_plan(&stricter).await.unwrap();
    let full = menu::annotate(&w.store, w.store.menu(&week).await.unwrap())
        .await
        .unwrap();
    assert_eq!(full.note, None, "18 cards on screen: no note");
    w.store.save_plan(&plan).await.unwrap();
    assert!(menu.cards.iter().all(|c| c.origin
        == Origin::Agent {
            agent: AgentKind::Demo
        }));
    let expected: Vec<String> = demo::menu(&plan, 18, &HashSet::new())
        .cards
        .into_iter()
        .map(|c| c.title)
        .collect();
    assert_eq!(titles(&menu), expected);

    // Writing it again gives the same Menu.
    let again = write_menu(&w, &week).await;
    assert_eq!(
        titles(&again),
        expected,
        "the same Plan, the same Menu twice"
    );

    // A swap brings the next unused recipe, then the one after it.
    let ranked: Vec<&str> = demo::ranked(&plan)
        .iter()
        .map(|r| r.title.as_str())
        .collect();
    assert!(ranked.len() > 19, "room for two swaps");
    let out = again.cards[3].clone();
    let job = w.start_swap(&week, &out.id).await.unwrap();
    assert_eq!(
        finish_and_settle(&w.store, &job.id).await.status,
        JobStatus::Done
    );
    let swapped = w.store.menu(&week).await.unwrap();
    assert_eq!(swapped.cards.len(), 18);
    assert_eq!(swapped.cards[3].title, ranked[18], "the next unused recipe");
    assert!(!titles(&swapped).contains(&out.title));
    let job = w
        .start_swap(&week, &swapped.cards[3].id.clone())
        .await
        .unwrap();
    assert_eq!(
        finish_and_settle(&w.store, &job.id).await.status,
        JobStatus::Done
    );
    let swapped = w.store.menu(&week).await.unwrap();
    assert_eq!(swapped.cards[3].title, ranked[19], "and then the next");

    // The Demo Recipe for a card is its demo recipe, written without an Agent run, through check_draft.
    let card = swapped.cards[0].clone();
    let job = recipes::write_now(&w.store, &w.runner, &card.id)
        .await
        .unwrap();
    let job = finish(&w.store, &job.id).await;
    assert_eq!(job.status, JobStatus::Done, "{:?}", job.error);
    let written = w.store.recipe(&card.id).await.unwrap().unwrap();
    let source = demo::recipes()
        .iter()
        .find(|r| r.title == card.title)
        .unwrap();
    let mut source = source.clone();
    hellofork_core::nutrition::derive(&mut source);
    // ticket #148: and each step's picture, which the core adds on every read.
    let ingredients = source.ingredients.clone();
    for s in &mut source.steps {
        s.picture = hellofork_core::pictures::step_picture(s, &ingredients);
    }
    // end ticket #148
    assert_eq!(written.draft, source);
    assert_eq!(
        written.origin,
        Origin::Agent {
            agent: AgentKind::Demo
        }
    );
}

#[tokio::test]
async fn avoid_lists_that_leave_too_few_demo_recipes_give_a_smaller_menu_that_says_so() {
    // Vegetarian and no milk, wheat or soy: only a few demo recipes are left.
    let plan = Plan {
        diet: Some(Diet::Vegetarian),
        avoid_allergens: vec![Allergen::Milk, Allergen::Wheat, Allergen::Soy],
        recipes_per_week: 3,
        ..plan()
    };
    let fit = demo::fitting_count(&plan);
    assert!(fit > 0 && fit < menu::card_count(&plan), "{fit}");
    let (_dir, w) = demo_writer(&plan).await;
    let week = this_week();
    let menu = write_menu(&w, &week).await;
    assert_eq!(menu.status, MenuStatus::Ready);
    assert_eq!(menu.cards.len(), fit);
    let note = menu.note.clone().expect("the Menu says why it's short");
    assert!(note.contains(&format!("Only {fit} demo recipe")), "{note}");
    assert!(note.contains("pick a real Agent in Settings"), "{note}");

    // Nothing fits at all: the Menu fails and says so in words.
    let none = Plan {
        diet: Some(Diet::Vegetarian),
        avoid_allergens: vec![
            Allergen::Milk,
            Allergen::Wheat,
            Allergen::Soy,
            Allergen::Sesame,
        ],
        avoid_ingredients: vec!["beans".into(), "lentils".into(), "chickpeas".into()],
        ..plan.clone()
    };
    assert_eq!(demo::fitting_count(&none), 0);
    w.store.save_plan(&none).await.unwrap();
    let job = w.start_menu(&week).await.unwrap();
    let job = finish(&w.store, &job.id).await;
    assert_eq!(job.status, JobStatus::Failed);
    let failed = menu::annotate(&w.store, w.store.menu(&week).await.unwrap())
        .await
        .unwrap();
    assert_eq!(failed.status, MenuStatus::Failed);
    assert_eq!(failed.error.as_deref(), Some(menu::DEMO_NONE_FIT));
}

#[test]
fn a_swap_with_every_fitting_recipe_on_the_menu_brings_none() {
    let plan = plan();
    let ranked = demo::ranked(&plan);
    let all: HashSet<String> = ranked.iter().skip(1).map(|r| norm(&r.title)).collect();
    let old = menu::cards_from_draft(
        MenuDraft {
            cards: vec![demo::card_draft(ranked[0])],
        },
        &plan,
        AgentKind::Demo,
        &HashSet::new(),
    )
    .pop()
    .unwrap();
    assert!(
        demo::swap(&plan, &old, &all, &HashSet::new())
            .cards
            .is_empty()
    );
}

#[tokio::test]
async fn a_recipe_swapped_out_doesnt_come_back_that_week() {
    let plan = plan();
    let (_dir, w) = demo_writer(&plan).await;
    // A week no other test uses: running jobs are tracked per week for the whole process, so this test's many
    // swaps would refuse other tests' Menus on this week.
    let week = weeks::shift(&this_week(), 9).unwrap();
    let menu = write_menu(&w, &week).await;
    let fitting = demo::fitting_count(&plan);
    assert!(fitting > 19, "room for two swaps");
    let mut gone: Vec<String> = Vec::new();
    // Swap the second card, then its replacement, then the first card: before the fix the third swap
    // brought back the second card's recipe (the next one after the first card).
    for at in [1, 1, 0] {
        let out = w.store.menu(&week).await.unwrap().cards[at].clone();
        gone.push(out.title.clone());
        let job = w.start_swap(&week, &out.id).await.unwrap();
        assert_eq!(
            finish_and_settle(&w.store, &job.id).await.status,
            JobStatus::Done
        );
    }
    let now = titles(&w.store.menu(&week).await.unwrap());
    assert_eq!(now.len(), menu.cards.len());
    for t in &gone {
        assert!(
            !now.contains(t),
            "{t} was swapped out this week and came back"
        );
    }
    // Every fitting recipe shown: a further swap may reuse one, and still never repeats the Menu.
    for _ in 0..fitting {
        let out = w.store.menu(&week).await.unwrap().cards[0].clone();
        let job = w.start_swap(&week, &out.id).await.unwrap();
        assert_eq!(
            finish_and_settle(&w.store, &job.id).await.status,
            JobStatus::Done
        );
        let now = titles(&w.store.menu(&week).await.unwrap());
        let unique: HashSet<&String> = now.iter().collect();
        assert_eq!(unique.len(), now.len(), "no dish twice on the Menu");
    }
}

// ---------------------------------------------------------------- Demo in the app

fn core() -> (tempfile::TempDir, tempfile::TempDir, Core) {
    let data = tempfile::tempdir().unwrap();
    let agents = tempfile::tempdir().unwrap();
    let core = Core::new(CoreConfig {
        data_dir: data.path().to_path_buf(),
        yt_dlp: None,
        ffmpeg: Some(PathBuf::from("/nonexistent/ffmpeg")),
        web_dist: None,
        agent_dirs: Some(vec![agents.path().to_path_buf()]),
    });
    (data, agents, core)
}

async fn call(core: &Core, method: &str, args: Value) -> Value {
    core.call(method, args)
        .await
        .unwrap_or_else(|e| panic!("{method}: {e}"))
}

#[tokio::test]
async fn demo_needs_no_install_or_sign_in_and_never_reaches_instacart() {
    let (_data, _agents, core) = core();
    let status: AgentStatus =
        serde_json::from_value(call(&core, "agent.detect", json!({"kind": "demo"})).await).unwrap();
    assert!(status.installed);
    assert_eq!(status.signed_in, Some(true));
    let claude: AgentStatus =
        serde_json::from_value(call(&core, "agent.detect", json!({"kind": "claude"})).await)
            .unwrap();
    assert!(!claude.installed, "no Agent CLI on this machine");

    let reach: ReachCheck =
        serde_json::from_value(call(&core, "agent.checkInstacart", json!({"kind": "demo"})).await)
            .unwrap();
    assert_eq!(reach.reach, InstacartReach::ListOnly);
    assert_eq!(reach.agent, AgentKind::Demo);
    let stores = core
        .call(
            "agent.listStores",
            json!({"kind": "demo", "postalCode": "02139"}),
        )
        .await
        .unwrap_err();
    assert_eq!(stores.code, ErrorCode::Invalid);
    for method in ["agent.install", "agent.signIn"] {
        let err = core
            .call(method, json!({"kind": "demo"}))
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::Invalid, "{method}");
    }

    // Even with a full-cart reach saved by hand, a Demo Order is refused: the Store list only.
    call(
        &core,
        "settings.update",
        json!({"patch": {"agent": "demo", "reach": {
            "agent": "demo", "reach": "full_cart_fill", "detail": "", "setup": null,
            "checkedAt": "2026-12-01T00:00:00Z"
        }}}),
    )
    .await;
    let week = this_week();
    let err = core
        .call("order.start", json!({ "week": week }))
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid, "{err}");
    assert!(err.message.contains("Store list"), "{}", err.message);
    let db = core.store().await.unwrap();
    assert!(
        db.recent_jobs(100)
            .await
            .unwrap()
            .iter()
            .all(|j| j.kind != JobKind::Order),
        "no Order job, so no cart call"
    );

    // Video import needs a real Agent.
    let err = core
        .call(
            "videoImport.start",
            json!({"url": "https://www.instagram.com/reel/demo/", "week": week}),
        )
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
    assert!(err.message.contains("real Agent"), "{}", err.message);
}

#[tokio::test]
async fn switching_from_demo_to_a_real_agent_keeps_the_plan_and_pantry() {
    let (_data, _agents, core) = core();
    call(
        &core,
        "settings.update",
        json!({"patch": {"agent": "demo", "reach": null, "onboarded": true}}),
    )
    .await;
    let plan = serde_json::to_value(plan()).unwrap();
    call(&core, "menu.savePlan", json!({ "plan": plan })).await;
    let staples = json!(["salt", "olive oil", "rice"]);
    call(
        &core,
        "settings.update",
        json!({"patch": {"staples": staples}}),
    )
    .await;

    // Settings → Change AI → Claude Code.
    let switched: Settings = serde_json::from_value(
        call(
            &core,
            "settings.update",
            json!({"patch": {"agent": "claude", "reach": null}}),
        )
        .await,
    )
    .unwrap();
    assert_eq!(switched.agent, Some(AgentKind::Claude));
    assert!(switched.onboarded);
    assert_eq!(serde_json::to_value(&switched.staples).unwrap(), staples);
    assert_eq!(call(&core, "menu.getPlan", Value::Null).await, plan);
}

/// Switching to Demo and back keeps the Store the person picked (ticket #114): the Agent switch sends the Agent
/// and clears the reach, nothing else.
#[tokio::test]
async fn the_store_survives_switching_to_demo_and_back() {
    let store = Store::in_memory().await.unwrap();
    let safeway = hellofork_core::types::Store {
        id: "safeway".into(),
        name: "Safeway".into(),
        logo_url: None,
        source: StoreSource::Instacart,
    };
    store
        .update_settings(SettingsPatch {
            agent: Some(Some(AgentKind::Claude)),
            store: Some(Some(safeway.clone())),
            postal_code: Some(Some("94110".into())),
            ..Default::default()
        })
        .await
        .unwrap();
    for agent in [AgentKind::Demo, AgentKind::Claude] {
        let s = store
            .update_settings(SettingsPatch {
                agent: Some(Some(agent)),
                reach: Some(None),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(s.agent, Some(agent));
        assert_eq!(s.store.as_ref(), Some(&safeway));
        assert_eq!(s.postal_code.as_deref(), Some("94110"));
    }
}
