//! Goals and nutrition goals (ticket #106): the Plan keeps both lists (up to 3 each, old Plans load empty), the
//! Menu and swap prompts carry them, a nutrition goal's badge follows the core's fixed per-serving thresholds, and
//! a Demo Menu's cards wear the badges of the Plan's nutrition goals their Recipes meet.
#![cfg(unix)]

use std::time::Duration;

use hellofork_core::agent::{AgentRunner, Finder};
use hellofork_core::goals::{self, badges};
use hellofork_core::menu::{self, MenuWriter};
use hellofork_core::types::*;
use hellofork_core::{ErrorCode, Store, cookbook, recipes, similar, weeks};
use serde_json::json;

fn plan() -> Plan {
    Plan {
        preferences: vec![Preference::QuickAndEasy],
        people: 2,
        recipes_per_week: 3,
        avoid_allergens: vec![],
        avoid_ingredients: vec![],
        notes: String::new(),
        diet: None,
        tastes: Tastes::default(),
        goals: vec![Goal::SaveMoney, Goal::SaveTime],
        nutrition_goals: vec![NutritionGoal::HighProtein, NutritionGoal::CalorieSmart],
    }
}

/// A per-serving Nutrition with these figures and the rest zero.
fn per_serving(kcal: f64, protein: f64, carbs: f64, fiber: f64, sodium: f64) -> Nutrition {
    Nutrition {
        energy_kcal: kcal,
        fat_g: 0.0,
        saturated_fat_g: 0.0,
        carbohydrate_g: carbs,
        sugar_g: 0.0,
        dietary_fiber_g: fiber,
        protein_g: protein,
        cholesterol_mg: 0.0,
        sodium_mg: sodium,
    }
}

fn badge_of(goal: NutritionGoal, n: &Nutrition) -> Option<String> {
    goal.badge(n).map(|b| b.text)
}

// ---------------------------------------------------------------- the Plan

#[tokio::test]
async fn the_plan_keeps_both_lists_and_old_plans_load_empty() {
    let store = Store::in_memory().await.unwrap();
    store.save_plan(&plan()).await.unwrap();
    let back = store.plan().await.unwrap().unwrap();
    assert_eq!(back.goals, [Goal::SaveMoney, Goal::SaveTime]);
    assert_eq!(
        back.nutrition_goals,
        [NutritionGoal::HighProtein, NutritionGoal::CalorieSmart]
    );

    // A Plan saved before ticket #106 has neither field.
    let old: Plan = serde_json::from_value(json!({
        "preferences": ["veggie"], "people": 2, "recipesPerWeek": 3, "avoidAllergens": [],
        "avoidIngredients": [], "notes": "", "diet": null, "tastes": {"likes": [], "dislikes": []}
    }))
    .unwrap();
    assert!(old.goals.is_empty());
    assert!(old.nutrition_goals.is_empty());
    store.save_plan(&old).await.unwrap();
    assert_eq!(store.plan().await.unwrap().unwrap(), old);
}

#[tokio::test]
async fn a_plan_takes_up_to_three_of_each_none_twice() {
    let store = Store::in_memory().await.unwrap();
    let four = Plan {
        goals: vec![
            Goal::SaveMoney,
            Goal::SaveTime,
            Goal::EatHealthier,
            Goal::CookAsAFamily,
        ],
        ..plan()
    };
    let e = store.save_plan(&four).await.unwrap_err();
    assert_eq!(e.code, ErrorCode::Invalid);
    assert_eq!(e.message, "pick up to 3 goals");

    let four = Plan {
        nutrition_goals: vec![
            NutritionGoal::HighProtein,
            NutritionGoal::CalorieSmart,
            NutritionGoal::LowerCarb,
            NutritionGoal::HighFiber,
        ],
        ..plan()
    };
    let e = store.save_plan(&four).await.unwrap_err();
    assert_eq!(e.message, "pick up to 3 nutrition goals");

    let twice = Plan {
        goals: vec![Goal::SaveTime, Goal::SaveTime],
        ..plan()
    };
    let e = store.save_plan(&twice).await.unwrap_err();
    assert_eq!(e.message, "one of the goals is picked twice");

    let three = Plan {
        goals: vec![Goal::SaveMoney, Goal::SaveTime, Goal::EatHealthier],
        nutrition_goals: vec![
            NutritionGoal::HighProtein,
            NutritionGoal::LowerCarb,
            NutritionGoal::LowerSodium,
        ],
        ..plan()
    };
    store.save_plan(&three).await.unwrap();
}

// ---------------------------------------------------------------- the prompts

#[test]
fn the_menu_and_swap_prompts_carry_the_goals() {
    let p = plan();
    let m = menu::menu_prompt(&p, 9);
    assert!(m.contains("- Goals: Save money, Save time"), "{m}");
    assert!(m.contains("- Nutrition goals: High protein, Calorie smart"));
    // Save money is steered through the prompt: cheaper ingredients.
    assert!(m.contains("Save money (build cards on cheaper ingredients"));
    assert!(m.contains("Save time (more quick cards"));
    assert!(m.contains(
        "Their nutrition goals: High protein (30 g or more protein per serving); Calorie smart (650 kcal or less per serving)."
    ));
    let draft: MenuDraft = serde_json::from_value(json!({"cards": [{
        "title": "Honey Garlic Chicken", "subtitle": "with Rice", "totalMinutes": 30, "calories": 600,
        "difficulty": "easy", "tags": [], "preferences": [], "mainProtein": "chicken"
    }]}))
    .unwrap();
    let cards = menu::cards_from_draft(draft, &p, AgentKind::Claude, &Default::default());
    let s = menu::swap_prompt(&p, &cards[0], &cards);
    assert!(s.contains("Save money (build cards on cheaper ingredients"));
    assert!(s.contains("Their nutrition goals: High protein"));
    assert!(!s.contains("{{"));

    // No goals: the Plan lines say none and no goal rule is added.
    let none = Plan {
        goals: vec![],
        nutrition_goals: vec![],
        ..plan()
    };
    let m = menu::menu_prompt(&none, 9);
    assert!(m.contains("- Goals: none\n- Nutrition goals: none"));
    assert!(!m.contains("Steer the week toward"));
    assert!(!m.contains("Their nutrition goals"));
}

// ---------------------------------------------------------------- the thresholds

#[test]
fn badge_thresholds_follow_the_core_targets() {
    use NutritionGoal::*;
    // High protein: 30 g or more, compared as the badge shows it.
    let n = per_serving(700.0, 30.0, 80.0, 0.0, 1000.0);
    assert_eq!(
        badge_of(HighProtein, &n).as_deref(),
        Some("High protein · 30 g")
    );
    let n = per_serving(700.0, 29.4, 80.0, 0.0, 1000.0);
    assert_eq!(badge_of(HighProtein, &n), None);
    let n = per_serving(700.0, 37.6, 80.0, 0.0, 1000.0);
    assert_eq!(
        badge_of(HighProtein, &n).as_deref(),
        Some("High protein · 38 g")
    );

    // Calorie smart: 650 kcal or less; no energy figure, no badge.
    let n = per_serving(650.0, 0.0, 0.0, 0.0, 0.0);
    assert_eq!(
        badge_of(CalorieSmart, &n).as_deref(),
        Some("Calorie smart · 650 kcal")
    );
    let n = per_serving(651.0, 0.0, 0.0, 0.0, 0.0);
    assert_eq!(badge_of(CalorieSmart, &n), None);
    assert_eq!(
        badge_of(CalorieSmart, &per_serving(0.0, 0.0, 0.0, 0.0, 0.0)),
        None
    );

    // Lower carb: carbohydrate under 45% of the energy (4 kcal per gram): 600 kcal → under 67.5 g.
    let n = per_serving(600.0, 0.0, 67.0, 0.0, 0.0);
    assert_eq!(
        badge_of(LowerCarb, &n).as_deref(),
        Some("Lower carb · 67 g carbs")
    );
    let n = per_serving(600.0, 0.0, 67.5, 0.0, 0.0);
    assert_eq!(badge_of(LowerCarb, &n), None);

    // High fiber: a third of the 28 g Adequate Intake (9.3 g), so 10 g as whole grams.
    let n = per_serving(600.0, 0.0, 0.0, 9.6, 0.0);
    assert_eq!(
        badge_of(HighFiber, &n).as_deref(),
        Some("High fiber · 10 g fiber")
    );
    let n = per_serving(600.0, 0.0, 0.0, 9.4, 0.0);
    assert_eq!(badge_of(HighFiber, &n), None);

    // Lower sodium: a third of the 2,300 mg CDRR (766.7 mg), so 766 mg as whole milligrams.
    let n = per_serving(600.0, 0.0, 0.0, 0.0, 766.0);
    assert_eq!(
        badge_of(LowerSodium, &n).as_deref(),
        Some("Lower sodium · 766 mg sodium")
    );
    let n = per_serving(600.0, 0.0, 0.0, 0.0, 767.0);
    assert_eq!(badge_of(LowerSodium, &n), None);

    // A figure that isn't a number gives no badge.
    let n = per_serving(f64::NAN, f64::NAN, f64::NAN, f64::NAN, f64::NAN);
    assert!(badges(&n).is_empty());

    // No energy means nothing was counted: no badge, not even Lower sodium at 0 mg or High protein.
    assert!(badges(&per_serving(0.0, 40.0, 0.0, 12.0, 0.0)).is_empty());

    // Every goal met, in the goals' order; kept to a Plan's goals in the Plan's order.
    let all = badges(&per_serving(500.0, 40.0, 30.0, 12.0, 500.0));
    let order: Vec<NutritionGoal> = all.iter().map(|b| b.goal).collect();
    assert_eq!(order, NutritionGoal::ALL);
    let kept = goals::for_plan(&all, &[LowerSodium, HighProtein]);
    let kept: Vec<NutritionGoal> = kept.iter().map(|b| b.goal).collect();
    assert_eq!(kept, [LowerSodium, HighProtein]);
}

// ---------------------------------------------------------------- the Demo Menu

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
    let dir = tempfile::tempdir().unwrap();
    let runner = AgentRunner::with_finder(Finder::with_dirs(vec![dir.path().to_path_buf()]));
    let w = MenuWriter {
        store,
        runner,
        agent: AgentKind::Demo,
    };
    (dir, w)
}

/// The week's Menu once every card's Recipe is written.
async fn written(w: &MenuWriter, week: &str) -> Menu {
    let job = w.start_menu(week).await.unwrap();
    for _ in 0..400 {
        let menu = menu::view(&w.store, week).await.unwrap();
        let ready = menu.status == MenuStatus::Ready
            && w.store.job(&job.id).await.unwrap().unwrap().status == JobStatus::Done;
        if ready {
            // The background writer may still be on one card: write the rest now (cards being written are skipped).
            recipes::write_week(&w.store, &w.runner, week)
                .await
                .unwrap();
            let menu = menu::view(&w.store, week).await.unwrap();
            if menu
                .cards
                .iter()
                .all(|c| c.recipe_status == RecipeStatus::Ready)
            {
                return menu;
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the Demo Menu's Recipes were never all written");
}

#[tokio::test]
async fn a_demo_menu_shows_the_badges_of_the_plans_nutrition_goals() {
    let plan = plan();
    let (_dir, w) = demo_writer(&plan).await;
    // Its own week: Menu jobs are tracked per week for the whole test process.
    let week = weeks::shift(&weeks::week_id(weeks::today()), 21).unwrap();
    let menu = written(&w, &week).await;
    assert!(!menu.cards.is_empty());

    let mut shown = 0;
    for card in &menu.cards {
        let recipe = w.store.recipe(&card.id).await.unwrap().unwrap();
        // Exactly the Plan's nutrition goals this Recipe's own nutrition meets, in the Plan's order.
        let expected: Vec<GoalBadge> = plan
            .nutrition_goals
            .iter()
            .filter_map(|g| g.badge(&recipe.draft.nutrition))
            .collect();
        assert_eq!(card.badges, expected, "{}", card.title);
        shown += card.badges.len();
    }
    assert!(shown > 0, "a Demo Menu shows badges");
    assert!(
        menu.cards
            .iter()
            .flat_map(|c| &c.badges)
            .any(|b| b.goal == NutritionGoal::HighProtein && b.text.starts_with("High protein · ")),
        "a high-protein demo recipe wears its badge"
    );

    // Ticket #142: the Cookbook and Similar recipes show the same badges as the Menu, never every goal met. At
    // least one Recipe meets a goal outside the Plan, so a card that kept every badge would show it.
    let mut outside = 0;
    for card in &menu.cards {
        let recipe = w.store.recipe(&card.id).await.unwrap().unwrap();
        outside += badges(&recipe.draft.nutrition).len() - card.badges.len();
        cookbook::save(&w.store, &card.id).await.unwrap();
    }
    assert!(
        outside > 0,
        "some Recipe meets a nutrition goal the Plan doesn't have"
    );
    let kept = cookbook::list(&w.store).await.unwrap();
    assert_eq!(kept.len(), menu.cards.len());
    for entry in &kept {
        let on_menu = menu.cards.iter().find(|c| c.id == entry.card.id).unwrap();
        assert_eq!(
            entry.card.badges, on_menu.badges,
            "Cookbook: {}",
            entry.card.title
        );
    }
    let alike = similar::similar(&w.store, &menu.cards[0].id).await.unwrap();
    assert!(!alike.is_empty(), "the demo Menu has similar Recipes");
    for card in &alike {
        let recipe = w.store.recipe(&card.id).await.unwrap().unwrap();
        let expected: Vec<GoalBadge> = plan
            .nutrition_goals
            .iter()
            .filter_map(|g| g.badge(&recipe.draft.nutrition))
            .collect();
        assert_eq!(card.badges, expected, "Similar: {}", card.title);
    }

    // Without nutrition goals, the same Menu shows none.
    w.store
        .save_plan(&Plan {
            nutrition_goals: vec![],
            ..plan.clone()
        })
        .await
        .unwrap();
    let bare = menu::view(&w.store, &week).await.unwrap();
    assert!(bare.cards.iter().all(|c| c.badges.is_empty()));
    let kept = cookbook::list(&w.store).await.unwrap();
    assert!(kept.iter().all(|e| e.card.badges.is_empty()));
}
