//! Price estimates (ticket #107): known answers worked out by hand from `data/us-prices.tsv`, the Box total
//! leaving Pantry items out until the person moves them, partial estimates, the Plan's week, the Save money goal
//! taking cheaper recipes first, and the shared fixtures holding the core's own figures.

use std::path::PathBuf;

use hellofork_core::agent::demo;
use hellofork_core::menu::suggested_picks;
use hellofork_core::prices::{
    TABLE_TSV, box_estimate, estimate, line_cost, plan_estimate, prices, recipe_estimate,
};
use hellofork_core::shopping::{BoxMarks, build_box};
use hellofork_core::types::*;
use hellofork_core::{Core, CoreConfig};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

fn fixture<T: DeserializeOwned>(name: &str) -> T {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../src/data/fixtures")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
}

fn ing(name: &str, amount: Option<f64>, unit: Unit, pantry: bool) -> Ingredient {
    Ingredient {
        id: format!("i_{name}"),
        name: name.into(),
        amount,
        unit,
        pantry,
        note: None,
        contains: vec![],
    }
}

/// Equal to a hundredth of a cent (a package's pound is 453.59237 g, the table's 453.592 g).
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-4
}

/// Chicken, rice and broccoli for 2, checked by hand against the table:
/// - Chicken breast, 1 lb × $4.161/lb (bls:FF1101) = $4.161
/// - White rice, 1 cup = 185 g (USDA cup weight) × $1.083 / 453.592 g (bls:701312) = $0.44171
/// - Broccoli, 8 oz = 0.5 lb × $3.024/lb (ers:broccoli) = $1.512
/// - Olive oil (Pantry) and salt (to taste, a Staple): left out
///
/// $6.11471 ÷ 2 servings = $3.057 → $3.06, every line priced.
fn chicken_rice() -> Vec<Ingredient> {
    vec![
        ing("Chicken breast", Some(1.0), Unit::Lb, false),
        ing("White rice", Some(1.0), Unit::Cup, false),
        ing("Broccoli", Some(8.0), Unit::Oz, false),
        ing("Olive oil", Some(1.0), Unit::Tbsp, true),
        ing("Salt", None, Unit::ToTaste, false),
    ]
}

/// Beef and bean chili for 4, checked by hand against the table:
/// - Ground beef, 1 lb × $6.770/lb (bls:703112) = $6.770
/// - Black beans, 2 cans of 15 oz = 1.875 lb × $1.310/lb (ers:canned-beans) = $2.45625
/// - Onion, 1 = 110 g (USDA medium onion) × $1.062 / 453.592 g (ers:onions) = $0.25755
/// - Cheddar cheese, 4 oz = 0.25 lb × $5.918/lb (bls:710212) = $1.4795
/// - Soy sauce: no public price, so the estimate is partial
///
/// $10.96330 ÷ 4 servings = $2.741 → $2.74, partial.
fn beef_chili() -> Vec<Ingredient> {
    vec![
        ing("Ground beef", Some(1.0), Unit::Lb, false),
        ing("Black beans", Some(2.0), Unit::Can, false),
        ing("Onion", Some(1.0), Unit::Count, false),
        ing("Cheddar cheese", Some(4.0), Unit::Oz, false),
        ing("Soy sauce", Some(1.0), Unit::Tbsp, false),
    ]
}

#[test]
fn known_answers_checked_by_hand_against_the_table() {
    assert_eq!(
        estimate(&chicken_rice(), 2),
        Some(PriceEstimate {
            per_serving_usd: 3.06,
            partial: false
        })
    );
    assert_eq!(
        estimate(&beef_chili(), 4),
        Some(PriceEstimate {
            per_serving_usd: 2.74,
            partial: true
        })
    );
}

/// The planted-fault guard: every price row is pinned, so changing any one unit price fails here (and the
/// known answers above fail when it's one of theirs). Updating the table means updating this sum and
/// `data/PRICES.md` together.
#[test]
fn the_price_table_is_pinned() {
    let sum: f64 = prices().values().map(|p| p.usd).sum();
    assert!(
        close(sum, 188.148),
        "the price table changed (sum {sum:.3}): update data/PRICES.md and this test"
    );
    // Per kilogram too, so a changed weight shows even when the dollars stay put.
    let per_kg: f64 = prices().values().map(|p| p.per_gram() * 1000.0).sum();
    assert!(
        (per_kg - 401.9673).abs() < 1e-3,
        "the price table's weights changed (per-kg sum {per_kg:.4}): update data/PRICES.md and this test"
    );
    assert_eq!(prices().len(), 62);
    assert_eq!(TABLE_TSV.lines().count(), 63, "a header and 62 rows");
    let chicken = &prices()["bls:FF1101"];
    assert!(close(chicken.usd, 4.161) && close(chicken.grams, 453.592));
}

#[test]
fn nothing_priced_gives_no_estimate_and_pantry_items_never_count() {
    // Only unpriceable or Pantry ingredients: no figure at all, not $0.00.
    let none = vec![
        ing("Soy sauce", Some(2.0), Unit::Tbsp, false),
        ing("Olive oil", Some(1.0), Unit::Tbsp, true),
    ];
    assert_eq!(estimate(&none, 2), None);
    // A Pantry chicken breast is left out of the Recipe's figure.
    let mut pantry_chicken = chicken_rice();
    pantry_chicken[0].pantry = true;
    let without = estimate(&pantry_chicken, 2).unwrap();
    assert!(close(without.per_serving_usd, 0.98), "{without:?}"); // (0.44171 + 1.512) ÷ 2
    assert_eq!(estimate(&chicken_rice(), 0), None);
}

#[test]
fn a_box_line_is_whole_packages() {
    // 8 oz of broccoli is sold by the pound: one pound.
    assert!(close(
        line_cost("Broccoli", Some(8.0), Unit::Oz).unwrap(),
        3.024
    ));
    // 1.5 lb of chicken breast: two pounds.
    assert!(close(
        line_cost("Chicken breast", Some(1.5), Unit::Lb).unwrap(),
        2.0 * 4.161
    ));
    // Three cans of beans: three cans.
    assert!(close(
        line_cost("Black beans", Some(3.0), Unit::Can).unwrap(),
        3.0 * 15.0 / 16.0 * 1.310
    ));
    // To taste: one package.
    assert!(close(
        line_cost("Chicken breast", None, Unit::ToTaste).unwrap(),
        4.161
    ));
    assert_eq!(line_cost("Soy sauce", Some(1.0), Unit::Tbsp), None);
}

fn fixture_box(marks: &BoxMarks) -> WeekBox {
    let recipes: Vec<Recipe> = fixture("recipes.json");
    build_box("2026-W49".into(), 2, &recipes, &[], marks)
}

#[test]
fn the_box_total_leaves_pantry_items_out_until_they_move_to_the_order() {
    let b = fixture_box(&BoxMarks::default());
    let est = b
        .price_estimate
        .clone()
        .expect("the fixture Box can be priced");
    let order_total: f64 = b
        .lines
        .iter()
        .filter(|l| !l.pantry)
        .filter_map(|l| l.price_usd)
        .sum();
    assert!(close(est.total_usd, (order_total * 100.0).round() / 100.0));
    assert!(close(
        est.per_serving_usd,
        (order_total / 6.0 * 100.0).round() / 100.0
    )); // 2 people × 3 recipes
    // Some fixture lines (honey, soy sauce, salmon) have no public price.
    assert!(est.partial);

    // Broccoli is on the Order; moving it to the Pantry takes its price off the total, and back puts it on again.
    let broccoli = b
        .lines
        .iter()
        .find(|l| l.name == "Broccoli florets")
        .unwrap();
    let broccoli_usd = broccoli.price_usd.expect("broccoli is priced");
    assert!(!broccoli.pantry);
    let mut marks = BoxMarks::default();
    marks.pantry.insert(broccoli.id.clone(), true);
    let moved = fixture_box(&marks);
    let after = moved.price_estimate.clone().unwrap();
    assert!(
        close(after.total_usd, est.total_usd - broccoli_usd),
        "{after:?}"
    );
    marks.pantry.insert(broccoli.id.clone(), false);
    assert_eq!(fixture_box(&marks).price_estimate, Some(est.clone()));

    // Butter is a Pantry Staple: priced, but out of the total until the person adds it to the Order.
    let butter = b.lines.iter().find(|l| l.name == "Butter").unwrap();
    assert!(butter.pantry);
    let butter_usd = butter.price_usd.expect("butter is priced");
    let mut marks = BoxMarks::default();
    marks.pantry.insert(butter.id.clone(), false);
    let added = fixture_box(&marks).price_estimate.unwrap();
    assert!(
        close(added.total_usd, est.total_usd + butter_usd),
        "{added:?}"
    );
}

#[test]
fn a_box_with_only_pantry_or_unpriced_lines_has_no_estimate() {
    let line = |name: &str, price: Option<f64>, pantry: bool| BoxLine {
        id: name.to_lowercase(),
        name: name.into(),
        icon: String::new(),
        amount: Some(1.0),
        unit: Unit::Count,
        recipe_ids: vec!["r_1".into()],
        pantry,
        pantry_set_by_you: false,
        checked: false,
        search_phrase: name.to_lowercase(),
        count: 1,
        needs: None,
        price_usd: price,
    };
    assert_eq!(
        box_estimate(
            &[line("Salt", Some(1.0), true), line("Honey", None, false)],
            2,
            1
        ),
        None
    );
    assert_eq!(
        box_estimate(&[line("Onion", Some(0.26), false)], 2, 0),
        None
    );
    assert_eq!(
        box_estimate(
            &[line("Onion", Some(0.26), false), line("Honey", None, false)],
            1,
            2
        ),
        Some(WeekPriceEstimate {
            total_usd: 0.26,
            per_serving_usd: 0.13,
            partial: true
        })
    );
}

#[test]
fn a_plans_week_scales_with_people_and_recipes() {
    let two = plan_estimate(2, 3).expect("the demo recipes can be priced");
    let four = plan_estimate(4, 3).unwrap();
    assert!(two.per_serving_usd > 0.0);
    assert_eq!(two.per_serving_usd, four.per_serving_usd);
    assert!(close(two.total_usd, two.per_serving_usd * 6.0));
    assert!(close(four.total_usd, four.per_serving_usd * 12.0));
    // Works offline in Demo: no Agent, no network, just the bundled table.
    assert!(!two.partial);
}

#[tokio::test]
async fn the_plan_picker_reads_the_estimate_through_the_core_api_offline() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::new(CoreConfig::new(dir.path().to_path_buf()));
    let got = core
        .call(
            "menu.priceEstimate",
            json!({"people": 2, "recipesPerWeek": 3}),
        )
        .await
        .unwrap();
    assert_eq!(got, serde_json::to_value(plan_estimate(2, 3)).unwrap());
    assert_eq!(got["partial"], false);
}

fn plan(goals: Vec<Goal>) -> Plan {
    Plan {
        preferences: vec![],
        people: 2,
        recipes_per_week: 3,
        avoid_allergens: vec![],
        avoid_ingredients: vec![],
        notes: String::new(),
        diet: None,
        tastes: Tastes::default(),
        goals,
        nutrition_goals: vec![],
    }
}

/// The mean of the full Price estimates among `recipes` (a partial one leaves out what it can't price).
fn mean_price(recipes: &[&RecipeDraft]) -> f64 {
    let figures: Vec<f64> = recipes
        .iter()
        .filter_map(|r| recipe_estimate(r))
        .filter(|e| !e.partial)
        .map(|e| e.per_serving_usd)
        .collect();
    figures.iter().sum::<f64>() / figures.len() as f64
}

#[test]
fn save_money_puts_cheaper_demo_recipes_first() {
    let plain = demo::ranked(&plan(vec![]));
    let saving = demo::ranked(&plan(vec![Goal::SaveMoney]));
    assert_eq!(plain.len(), saving.len(), "the goal only reorders");
    let first = |r: &[&'static RecipeDraft]| -> Vec<&'static RecipeDraft> { r[..3].to_vec() };
    assert!(
        mean_price(&first(&saving)) < mean_price(&plain),
        "Save money's first three cost no less than the typical fully priced demo recipe"
    );
    // With no preferences or likes, Save money's order is simply cheapest first; partial estimates rank like none.
    let prices: Vec<f64> = saving
        .iter()
        .map(|r| {
            recipe_estimate(r)
                .filter(|e| !e.partial)
                .map_or(f64::INFINITY, |e| e.per_serving_usd)
        })
        .collect();
    assert!(
        prices.windows(2).all(|w| w[0] <= w[1]),
        "not cheapest first: {prices:?}"
    );
}

fn card(id: &str, price: Option<f64>, prefs: &[Preference]) -> RecipeCard {
    partial_card(id, price, false, prefs)
}

fn partial_card(id: &str, price: Option<f64>, partial: bool, prefs: &[Preference]) -> RecipeCard {
    let menu: Menu = fixture("menu.json");
    RecipeCard {
        id: id.into(),
        preferences: prefs.to_vec(),
        price_estimate: price.map(|p| PriceEstimate {
            per_serving_usd: p,
            partial,
        }),
        ..menu.cards[0].clone()
    }
}

#[test]
fn save_money_takes_the_cheapest_cards_first_for_pick_for_me() {
    let cards = vec![
        card("a", Some(5.0), &[Preference::Veggie]),
        card("b", None, &[Preference::Veggie]),
        card("c", Some(2.0), &[]),
        card("d", Some(3.0), &[Preference::Veggie]),
    ];
    let prefs = [Preference::Veggie];
    // Without the goal: display order within each group.
    assert_eq!(suggested_picks(&cards, &prefs, false), ["a", "b", "d", "c"]);
    // With it: cheapest first within each group, cards without an estimate last.
    assert_eq!(suggested_picks(&cards, &prefs, true), ["d", "a", "b", "c"]);
    assert_eq!(suggested_picks(&cards, &[], true), ["c", "d", "a", "b"]);
}

/// The Price estimates the core works out for the screens' fixtures, as the fixtures should hold them.
fn expected() -> Value {
    let menu: Menu = fixture("menu.json");
    let recipes: Vec<Recipe> = fixture("recipes.json");
    let week_box: WeekBox = fixture("box.json");
    // A card shows its written Recipe's estimate, as the store gives it; none before.
    let cards: serde_json::Map<String, Value> = menu
        .cards
        .iter()
        .map(|c| {
            let est = recipes
                .iter()
                .find(|r| r.id == c.id)
                .and_then(|r| recipe_estimate(&r.draft));
            (c.id.clone(), json!(est))
        })
        .collect();
    let lines: serde_json::Map<String, Value> = week_box
        .lines
        .iter()
        .map(|l| {
            let usd = line_cost(&l.name, l.amount, l.unit).map(|u| (u * 100.0).round() / 100.0);
            (l.id.clone(), json!(usd))
        })
        .collect();
    let priced: Vec<BoxLine> = week_box
        .lines
        .iter()
        .map(|l| BoxLine {
            price_usd: lines[&l.id].as_f64(),
            ..l.clone()
        })
        .collect();
    let total = box_estimate(&priced, week_box.people, week_box.recipe_ids.len());
    json!({"cards": cards, "boxLines": lines, "box": total, "plan": plan_estimate(2, 3)})
}

#[test]
fn the_fixtures_hold_the_cores_prices() {
    let want = expected();
    if std::env::var_os("UPDATE_FIXTURE_PRICES").is_some() {
        let out =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/fixture-prices.json");
        std::fs::create_dir_all(out.parent().unwrap()).unwrap();
        std::fs::write(&out, serde_json::to_string_pretty(&want).unwrap()).unwrap();
    }
    let menu: Value = fixture("menu.json");
    for c in menu["cards"].as_array().unwrap() {
        let id = c["id"].as_str().unwrap();
        assert_eq!(c["priceEstimate"], want["cards"][id], "menu.json {id}");
    }
    let week_box: Value = fixture("box.json");
    for l in week_box["lines"].as_array().unwrap() {
        let id = l["id"].as_str().unwrap();
        assert_eq!(l["priceUsd"], want["boxLines"][id], "box.json {id}");
    }
    assert_eq!(week_box["priceEstimate"], want["box"], "box.json");
    // The fake Menu adapter's Plan estimate (src/adapters/fixtures.ts) is the core's for 2 people × 3 recipes.
    let fake = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/adapters/fixtures.ts"),
    )
    .unwrap();
    let per_serving = want["plan"]["perServingUsd"].as_f64().unwrap();
    assert!(
        fake.contains(&format!("PLAN_PER_SERVING_USD = {per_serving}")),
        "src/adapters/fixtures.ts: PLAN_PER_SERVING_USD should be {per_serving}"
    );
}

#[test]
fn save_money_puts_partial_estimates_after_full_ones() {
    // A partial estimate looks cheap because it leaves out what it can't price (often the main protein).
    let cards = vec![
        partial_card("salmon", Some(0.5), true, &[]),
        card("none", None, &[]),
        card("chicken", Some(3.0), &[]),
        partial_card("shrimp", Some(0.4), true, &[]),
    ];
    assert_eq!(
        suggested_picks(&cards, &[], true),
        ["chicken", "shrimp", "salmon", "none"]
    );
}

#[test]
fn save_money_never_leads_with_recipes_it_cannot_fully_price() {
    let saving = demo::ranked(&plan(vec![Goal::SaveMoney]));
    for r in &saving[..3] {
        let est = recipe_estimate(r);
        assert!(
            est.as_ref().is_some_and(|e| !e.partial),
            "{} leads Save money with {est:?}",
            r.title
        );
    }
}
