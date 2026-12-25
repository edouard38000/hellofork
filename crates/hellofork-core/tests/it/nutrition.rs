//! Nutrition from ingredients (ticket #105), through the core API: three recipes checked against USDA's numbers
//! worked out by hand, the Agent's figures kept only where the table can't give one (and said so per nutrient),
//! old Recipes recomputed on first read, per serving at the chosen servings, and pinned table values so a
//! changed number in `data/usda-nutrition.tsv` fails here.
//!
//! The hand-worked numbers come from USDA FoodData Central's own CSV downloads (SR Legacy 2018-04), not from the
//! bundled table: grams of each ingredient × its value per 100 g ÷ 100, summed, ÷ servings.

use hellofork_core::nutrition::{TABLE_TSV, food_for, foods};
use hellofork_core::types::*;
use hellofork_core::{Core, CoreConfig, Store};
use serde_json::{Value, json};

fn ing(id: &str, name: &str, amount: Option<f64>, unit: Unit) -> Ingredient {
    Ingredient {
        id: id.into(),
        name: name.into(),
        amount,
        unit,
        pantry: false,
        note: None,
        contains: vec![],
    }
}

/// What an Agent might say: round numbers that are not USDA's, so a test can tell the two apart.
fn agent_figures() -> Nutrition {
    Nutrition {
        energy_kcal: 999.0,
        fat_g: 99.0,
        saturated_fat_g: 9.0,
        carbohydrate_g: 199.0,
        sugar_g: 19.0,
        dietary_fiber_g: 9.0,
        protein_g: 9.0,
        cholesterol_mg: 9.0,
        sodium_mg: 9.0,
    }
}

fn recipe(id: &str, servings: u8, ingredients: Vec<Ingredient>) -> Recipe {
    Recipe {
        id: id.into(),
        draft: RecipeDraft {
            title: id.into(),
            subtitle: String::new(),
            description: String::new(),
            total_minutes: 30,
            prep_minutes: 10,
            difficulty: Difficulty::Easy,
            tags: vec![],
            preferences: vec![],
            main_protein: String::new(),
            allergens: vec![],
            utensils: vec![],
            base_servings: servings,
            ingredients,
            nutrition: agent_figures(),
            nutrition_sources: NutritionSources::default(),
            agent_nutrition: None,
            salt_assumed: false,
            steps: vec![],
        },
        picture: DishPicture::default(),
        ingredient_icons: Default::default(),
        warnings: vec![],
        origin: Origin::Agent {
            agent: AgentKind::Claude,
        },
        created_at: "2026-12-01T00:00:00Z".into(),
    }
}

async fn core_with(recipes: &[Recipe]) -> (tempfile::TempDir, Core) {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::new(CoreConfig::new(dir.path()));
    let store = core.store().await.unwrap();
    for r in recipes {
        store.save_recipe(r).await.unwrap();
    }
    (dir, core)
}

async fn get(core: &Core, id: &str) -> Recipe {
    let v = core.call("recipe.get", json!({ "id": id })).await.unwrap();
    serde_json::from_value(v).unwrap()
}

/// `got` within 10% of `want` (the ticket's tolerance), or within 0.5 for small values.
fn near(what: &str, got: f64, want: f64) {
    let ok = (got - want).abs() <= (want.abs() * 0.10).max(0.5);
    assert!(ok, "{what}: got {got}, worked by hand {want}");
}

fn check(r: &Recipe, kcal: f64, fat: f64, carb: f64, protein: f64, sodium: f64) {
    let n = &r.draft.nutrition;
    near(&format!("{} energy", r.id), n.energy_kcal, kcal);
    near(&format!("{} fat", r.id), n.fat_g, fat);
    near(&format!("{} carbohydrate", r.id), n.carbohydrate_g, carb);
    near(&format!("{} protein", r.id), n.protein_g, protein);
    near(&format!("{} sodium", r.id), n.sodium_mg, sodium);
    let s = &r.draft.nutrition_sources;
    for (name, src) in [
        ("energy", s.energy_kcal),
        ("fat", s.fat_g),
        ("carbohydrate", s.carbohydrate_g),
        ("protein", s.protein_g),
        ("sodium", s.sodium_mg),
    ] {
        assert_eq!(src, NutrientSource::HelloFork, "{} {name}", r.id);
    }
    assert_eq!(r.draft.agent_nutrition, Some(agent_figures()), "{}", r.id);
}

/// Mass (oz), cup, tbsp, clove and count. Serves 2.
///   12 oz cod = 340.19 g × (82 kcal, 0.67 fat, 0 carb, 17.81 protein, 54 mg Na) / 100  [171955]
///   1 cup jasmine rice = 185 g × (365, 0.66, 79.95, 7.13, 5)                          [168877, cup 185 g]
///   2 tbsp olive oil = 27 g × (884, 100, 0, 0, 2)                                      [171413, tbsp 13.5 g]
///   2 cloves garlic = 6 g × (149, 0.5, 33.06, 6.36, 17)                                [169230, clove 3 g]
///   1 lemon = 58 g × (29, 0.3, 9.32, 1.1, 2)                                           [167746, fruit 58 g]
///   salt to taste = ¼ tsp a serving (ticket #125), 2 × 1.5 g × (0, 0, 0, 0, 38758)      [173468, tsp 6 g]
///   Total 1218.6 kcal, 30.8 g fat, 155.3 g carb, 74.9 g protein, 1358.3 mg Na; per serving:
fn cod() -> Recipe {
    recipe(
        "nut-cod",
        2,
        vec![
            ing("i1", "Cod fillets", Some(12.0), Unit::Oz),
            ing("i2", "Jasmine rice", Some(1.0), Unit::Cup),
            ing("i3", "Olive oil", Some(2.0), Unit::Tbsp),
            ing("i4", "Garlic", Some(2.0), Unit::Clove),
            ing("i5", "Lemon", Some(1.0), Unit::Count),
            ing("i6", "Salt", None, Unit::ToTaste),
        ],
    )
}
const COD: (f64, f64, f64, f64, f64) = (609.3, 15.4, 77.6, 37.4, 679.2);

/// Can, count and tsp. Serves 2.
///   1 can black beans = 425 g (whole can; USDA's row is solids and liquids) × (91, 0.29, 16.55, 6.03, 384)  [175188]
///   6 corn tortillas = 144 g × (218, 2.85, 44.64, 5.7, 45)                                     [175036, 24 g each]
///   1 avocado = 201 g × (160, 14.66, 8.53, 2, 7)                                               [171705]
///   1 red onion = 110 g × (40, 0.1, 9.34, 1.1, 4)                                              [170000, medium]
///   2 tsp chili powder = 5.4 g × (282, 14.28, 49.7, 13.46, 2867)                               [171319, tsp 2.7 g]
///   Total 1081.4 kcal, 35.6 g fat, 164.8 g carb, 39.8 g protein, 1870.0 mg Na; per serving:
fn tacos() -> Recipe {
    recipe(
        "nut-tacos",
        2,
        vec![
            ing("i1", "Black beans", Some(1.0), Unit::Can),
            ing("i2", "Corn tortillas", Some(6.0), Unit::Count),
            ing("i3", "Avocado", Some(1.0), Unit::Count),
            ing("i4", "Red onion", Some(1.0), Unit::Count),
            ing("i5", "Chili powder", Some(2.0), Unit::Tsp),
        ],
    )
}
const TACOS: (f64, f64, f64, f64, f64) = (540.7, 17.8, 82.4, 19.9, 935.0);

/// Lb, g, can, cup and tbsp. Serves 4.
///   1 lb ground beef (85/15) = 453.59 g × (215, 15, 0, 18.59, 66)      [171796]
///   200 g spaghetti = 200 g × (371, 1.51, 74.67, 13.04, 6)             [169736]
///   1 can crushed tomatoes = 794 g (28 oz) × (32, 0.28, 7.29, 1.64, 186) [170501]
///   ½ cup grated parmesan = 50 g × (420, 27.84, 13.91, 28.42, 1804)    [171247, cup 100 g]
///   1 tbsp vegetable oil = 13.6 g × (884, 100, 0, 0, 0)                [172370, tbsp 13.6 g]
///   Total 2301.5 kcal, 100.8 g fat, 214.1 g carb, 137.6 g protein, 2690.5 mg Na; per serving:
fn bolognese() -> Recipe {
    recipe(
        "nut-bolognese",
        4,
        vec![
            ing("i1", "Ground beef", Some(1.0), Unit::Lb),
            ing("i2", "Spaghetti", Some(200.0), Unit::G),
            ing("i3", "Crushed tomatoes", Some(1.0), Unit::Can),
            ing("i4", "Grated Parmesan", Some(0.5), Unit::Cup),
            ing("i5", "Vegetable oil", Some(1.0), Unit::Tbsp),
        ],
    )
}
const BOLOGNESE: (f64, f64, f64, f64, f64) = (575.4, 25.2, 53.5, 34.4, 672.6);

#[tokio::test]
async fn three_recipes_match_usda_worked_by_hand() {
    let (_dir, core) = core_with(&[cod(), tacos(), bolognese()]).await;
    for (id, (kcal, fat, carb, protein, sodium)) in [
        ("nut-cod", COD),
        ("nut-tacos", TACOS),
        ("nut-bolognese", BOLOGNESE),
    ] {
        let r = get(&core, id).await;
        check(&r, kcal, fat, carb, protein, sodium);
    }
    // Every nutrient of the cod has a USDA value for each ingredient: all nine are HelloFork's.
    let cod = get(&core, "nut-cod").await;
    assert_eq!(
        serde_json::to_value(&cod.draft.nutrition_sources).unwrap(),
        json!({
            "energyKcal": "hellofork", "fatG": "hellofork", "saturatedFatG": "hellofork",
            "carbohydrateG": "hellofork", "sugarG": "hellofork", "dietaryFiberG": "hellofork",
            "proteinG": "hellofork", "cholesterolMg": "hellofork", "sodiumMg": "hellofork"
        })
    );
}

/// `got` within 0.2 of `want` (two figures each rounded to 0.1).
fn exact(what: &str, got: f64, want: f64) {
    assert!((got - want).abs() <= 0.2, "{what}: got {got}, want {want}");
}

#[tokio::test]
async fn only_salt_counts_as_salt_to_taste() {
    // Unmeasured lines that name salt but aren't table salt add nothing.
    let mut list = vec![];
    for (i, name) in [
        "Salted butter",
        "Unsalted butter",
        "Salt-free seasoning",
        "No-salt seasoning",
        "Salt substitute",
        "Black pepper",
    ]
    .iter()
    .enumerate()
    {
        let mut r = cod();
        r.id = format!("nut-not-salt-{i}");
        r.draft.ingredients.retain(|i| i.name != "Salt");
        r.draft
            .ingredients
            .push(ing("i9", name, None, Unit::ToTaste));
        list.push(r);
    }
    let (_dir, core) = core_with(&list).await;
    for r in &list {
        let got = get(&core, &r.id).await;
        let name = &r.draft.ingredients.last().unwrap().name;
        assert!(!got.draft.salt_assumed, "{name}");
        exact(
            name,
            got.draft.nutrition.sodium_mg,
            COD.4 - SALT_TO_TASTE_MG,
        );
    }
}

/// Ticket #125: sodium per serving of one salt-to-taste line, ¼ tsp of USDA's table salt: 1.5 g × 38,758 mg / 100.
const SALT_TO_TASTE_MG: f64 = 581.37;

#[tokio::test]
async fn salt_to_taste_adds_a_quarter_teaspoon_per_serving() {
    // The cod without its salt line, then with it: the difference is the default, at every serving size.
    let mut plain = cod();
    plain.id = "nut-cod-unsalted".into();
    plain.draft.ingredients.retain(|i| i.name != "Salt");
    let mut twice = cod();
    twice.id = "nut-cod-twice".into();
    // Two unmeasured salt lines, one with pepper, still count one default; measured salted butter adds its own.
    twice.draft.ingredients.extend([
        ing("i7", "Kosher salt & pepper", None, Unit::ToTaste),
        ing("i8", "Salted butter", Some(1.0), Unit::Tbsp),
    ]);
    let (_dir, core) = core_with(&[cod(), plain, twice]).await;
    let salted = get(&core, "nut-cod").await;
    let unsalted = get(&core, "nut-cod-unsalted").await;
    exact(
        "salt to taste",
        salted.draft.nutrition.sodium_mg - unsalted.draft.nutrition.sodium_mg,
        SALT_TO_TASTE_MG,
    );
    assert!(salted.draft.salt_assumed);
    assert!(!unsalted.draft.salt_assumed);
    // Salt has no energy: only sodium moves.
    assert_eq!(
        salted.draft.nutrition.energy_kcal,
        unsalted.draft.nutrition.energy_kcal
    );
    let butter = get(&core, "nut-cod-twice").await;
    // 1 tbsp salted butter = 14.2 g × 643 mg / 100 = 91.3 mg, ÷ 2.
    near(
        "salt and salted butter",
        butter.draft.nutrition.sodium_mg,
        COD.4 + 45.65,
    );
    // The JSON says so only when it is true.
    let json = serde_json::to_value(&salted).unwrap();
    assert_eq!(json["saltAssumed"], json!(true));
    assert!(
        serde_json::to_value(&unsalted)
            .unwrap()
            .get("saltAssumed")
            .is_none()
    );

    // Per serving at every serving size.
    for people in [3u8, 6] {
        let v = core
            .call("recipe.scale", json!({ "id": "nut-cod", "people": people }))
            .await
            .unwrap();
        let scaled: ScaledRecipe = serde_json::from_value(v).unwrap();
        let v = core
            .call(
                "recipe.scale",
                json!({ "id": "nut-cod-unsalted", "people": people }),
            )
            .await
            .unwrap();
        let plain: ScaledRecipe = serde_json::from_value(v).unwrap();
        exact(
            &format!("{people} people salt to taste"),
            scaled.recipe.draft.nutrition.sodium_mg - plain.recipe.draft.nutrition.sodium_mg,
            SALT_TO_TASTE_MG,
        );
    }
}

#[tokio::test]
async fn lower_sodium_follows_the_salt_to_taste() {
    use hellofork_core::goals::badges;
    // Serves 2: 12 oz cod (340.19 g × 54 mg / 100 = 183.7 mg Na) and 4 tbsp grated parmesan (20 g × 1804 mg / 100
    // = 360.8 mg): 272.3 mg a serving, under the 766 mg Lower sodium line; salt to taste adds 581.4 mg and puts it
    // over.
    let unsalted = recipe(
        "nut-parmesan-cod",
        2,
        vec![
            ing("i1", "Cod fillets", Some(12.0), Unit::Oz),
            ing("i2", "Grated Parmesan", Some(4.0), Unit::Tbsp),
        ],
    );
    let mut salted = unsalted.clone();
    salted.id = "nut-parmesan-cod-salted".into();
    salted
        .draft
        .ingredients
        .push(ing("i3", "Salt", None, Unit::ToTaste));
    let (_dir, core) = core_with(&[unsalted, salted]).await;
    let lower = |r: &Recipe| {
        badges(&r.draft.nutrition)
            .iter()
            .any(|b| b.goal == NutritionGoal::LowerSodium)
    };
    let without = get(&core, "nut-parmesan-cod").await;
    near(
        "parmesan cod sodium",
        without.draft.nutrition.sodium_mg,
        272.3,
    );
    assert!(lower(&without), "{:?}", without.draft.nutrition);
    let with = get(&core, "nut-parmesan-cod-salted").await;
    near(
        "salted parmesan cod sodium",
        with.draft.nutrition.sodium_mg,
        853.6,
    );
    assert!(!lower(&with), "{:?}", with.draft.nutrition);
}

#[tokio::test]
async fn per_serving_follows_the_chosen_servings() {
    let (_dir, core) = core_with(&[bolognese()]).await;
    for people in [2u8, 3, 6] {
        let v = core
            .call(
                "recipe.scale",
                json!({ "id": "nut-bolognese", "people": people }),
            )
            .await
            .unwrap();
        let scaled: ScaledRecipe = serde_json::from_value(v).unwrap();
        let n = &scaled.recipe.draft.nutrition;
        // Kitchen rounding moves the amounts a little; per serving stays USDA's within the ticket's 10%.
        near(
            &format!("{people} people energy"),
            n.energy_kcal,
            BOLOGNESE.0,
        );
        near(
            &format!("{people} people protein"),
            n.protein_g,
            BOLOGNESE.3,
        );
        assert_eq!(
            scaled.recipe.draft.nutrition_sources.energy_kcal,
            NutrientSource::HelloFork
        );
    }
}

#[tokio::test]
async fn an_unknown_ingredient_keeps_the_agents_figures_and_says_so() {
    let mut r = cod();
    r.id = "nut-gochujang".into();
    r.draft
        .ingredients
        .push(ing("i7", "Gochujang", Some(2.0), Unit::Tbsp));
    // A known food in a unit it has no weight for is just as unknown.
    let mut s = cod();
    s.id = "nut-orzo".into();
    s.draft
        .ingredients
        .push(ing("i7", "Orzo", Some(1.0), Unit::Cup));
    let (_dir, core) = core_with(&[r, s]).await;
    for id in ["nut-gochujang", "nut-orzo"] {
        let got = get(&core, id).await;
        assert_eq!(got.draft.nutrition, agent_figures(), "{id}");
        let sources = serde_json::to_value(&got.draft.nutrition_sources).unwrap();
        for (k, v) in sources.as_object().unwrap() {
            assert_eq!(v, "agent", "{id} {k}");
        }
    }
}

#[tokio::test]
async fn a_nutrient_usda_leaves_out_is_the_agents_alone() {
    // Quinoa has no sugar value in SR Legacy: sugar is the Agent's, the rest HelloFork's.
    let r = recipe(
        "nut-quinoa",
        2,
        vec![ing("i1", "Quinoa", Some(1.0), Unit::Cup)],
    );
    let (_dir, core) = core_with(&[r]).await;
    let got = get(&core, "nut-quinoa").await;
    let s = &got.draft.nutrition_sources;
    assert_eq!(s.sugar_g, NutrientSource::Agent);
    assert_eq!(got.draft.nutrition.sugar_g, agent_figures().sugar_g);
    assert_eq!(s.energy_kcal, NutrientSource::HelloFork);
    assert_eq!(s.protein_g, NutrientSource::HelloFork);
    // 1 cup = 170 g × 368 kcal / 100 ÷ 2.
    near("quinoa energy", got.draft.nutrition.energy_kcal, 312.8);
}

#[tokio::test]
async fn old_recipes_are_recomputed_on_first_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hellofork.db");
    let store = Store::open_file(&path).await.unwrap();
    let old = cod();
    store.save_recipe(&old).await.unwrap();
    // The row as a build before this ticket stored it: the Agent's figures, no sources, no agentNutrition.
    let mut body = serde_json::to_value(&old).unwrap();
    body.as_object_mut().unwrap().remove("nutritionSources");
    body.as_object_mut().unwrap().remove("agentNutrition");
    let raw = sqlx::SqlitePool::connect(&format!("sqlite://{}", path.display()))
        .await
        .unwrap();
    sqlx::query("UPDATE recipes SET body = ? WHERE id = ?")
        .bind(body.to_string())
        .bind("nut-cod")
        .execute(&raw)
        .await
        .unwrap();
    raw.close().await;
    let loaded = store.recipe("nut-cod").await.unwrap().expect("saved");
    check(&loaded, COD.0, COD.1, COD.2, COD.3, COD.4);
    // Saved again and read again, it still falls back to the Agent's figures, never to its own earlier result.
    store.save_recipe(&loaded).await.unwrap();
    let again = store.recipe("nut-cod").await.unwrap().unwrap();
    assert_eq!(again, loaded);
}

#[test]
fn demo_recipes_use_the_same_computation() {
    // A demo recipe whose ingredients the table knows comes out HelloFork's after the same recipe checks.
    let draft = hellofork_core::agent::demo::recipes()
        .iter()
        .find(|r| r.title == "Spiced Tomato Baked Eggs")
        .expect("in the demo set")
        .clone();
    let mut d = draft.clone();
    hellofork_core::nutrition::derive(&mut d);
    assert_eq!(d.nutrition_sources.energy_kcal, NutrientSource::HelloFork);
    assert_eq!(d.agent_nutrition.as_ref(), Some(&draft.nutrition));
    assert_ne!(d.nutrition.energy_kcal, draft.nutrition.energy_kcal);
}

#[test]
fn the_agent_is_never_asked_for_the_cores_fields() {
    // The schema the Agent is shown and validated against (strict form and the runner's plain form alike).
    for schema in [
        hellofork_core::schema::agent_output("RecipeDraft").unwrap(),
        serde_json::to_value(schemars::schema_for!(RecipeDraft)).unwrap(),
    ] {
        let props = schema["properties"].as_object().unwrap();
        assert!(props.contains_key("nutrition"));
        assert!(!props.contains_key("nutritionSources"));
        assert!(!props.contains_key("agentNutrition"));
    }
}

#[test]
fn names_map_like_the_allergen_table() {
    let id = |n: &str| food_for(n).map(|f| f.fdc_id);
    assert_eq!(id("Boneless skinless chicken breasts"), Some(171077));
    assert_eq!(id("Chicken thighs"), Some(173627));
    assert_eq!(id("Jalapeño"), Some(168576));
    assert_eq!(id("Fresh flat-leaf parsley"), Some(170416));
    assert_eq!(id("Ground cumin"), Some(170923));
    assert_eq!(id("Ground beef"), Some(171796));
    assert_eq!(id("80/20 ground beef"), Some(174036));
    assert_eq!(id("Peanut butter"), Some(174266));
    assert_eq!(id("Red bell pepper"), Some(170108));
    // Unknown: a food the table hasn't got, two foods in one line, a word that changes the food.
    assert_eq!(id("Gochujang"), None);
    assert_eq!(id("Salt and pepper"), None);
    assert_eq!(id("Chicken teriyaki sauce"), None);
    assert_eq!(id("Dried basil"), None);
}

/// Planted fault: each value below is USDA's per 100 g, copied by hand from the SR Legacy CSVs. Change any one
/// in `data/usda-nutrition.tsv` and this fails.
#[test]
fn pinned_table_values() {
    // fdc_id, [kcal, fat, sat fat, carb, sugar, fibre, protein, cholesterol mg, sodium mg]
    let pinned: &[(u32, [f64; 9])] = &[
        (
            171955,
            [82.0, 0.67, 0.131, 0.0, 0.0, 0.0, 17.81, 43.0, 54.0],
        ),
        (
            168877,
            [365.0, 0.66, 0.18, 79.95, 0.12, 1.3, 7.13, 0.0, 5.0],
        ),
        (171413, [884.0, 100.0, 13.808, 0.0, 0.0, 0.0, 0.0, 0.0, 2.0]),
        (
            169230,
            [149.0, 0.5, 0.089, 33.06, 1.0, 2.1, 6.36, 0.0, 17.0],
        ),
        (167746, [29.0, 0.3, 0.039, 9.32, 2.5, 2.8, 1.1, 0.0, 2.0]),
        (
            175188,
            [91.0, 0.29, 0.075, 16.55, 0.23, 6.9, 6.03, 0.0, 384.0],
        ),
        (
            175036,
            [218.0, 2.85, 0.453, 44.64, 0.88, 6.3, 5.7, 0.0, 45.0],
        ),
        (
            171705,
            [160.0, 14.66, 2.126, 8.53, 0.66, 6.7, 2.0, 0.0, 7.0],
        ),
        (170000, [40.0, 0.1, 0.042, 9.34, 4.24, 1.7, 1.1, 0.0, 4.0]),
        (
            171319,
            [282.0, 14.28, 2.462, 49.7, 7.19, 34.8, 13.46, 0.0, 2867.0],
        ),
        (
            171796,
            [215.0, 15.0, 5.715, 0.0, 0.0, 0.0, 18.59, 68.0, 66.0],
        ),
        (
            169736,
            [371.0, 1.51, 0.277, 74.67, 2.67, 3.2, 13.04, 0.0, 6.0],
        ),
        (170501, [32.0, 0.28, 0.04, 7.29, 4.4, 1.9, 1.64, 0.0, 186.0]),
        (
            171247,
            [420.0, 27.84, 15.371, 13.91, 0.07, 0.0, 28.42, 86.0, 1804.0],
        ),
        (172370, [884.0, 100.0, 15.251, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ];
    for (id, want) in pinned {
        let food = &foods()[id];
        let got: Vec<f64> = food
            .per_100g
            .iter()
            .map(|v| v.expect("pinned values are all present"))
            .collect();
        assert_eq!(got, want.to_vec(), "{id} {}", food.description);
    }
}

/// Planted fault, for the whole table: a fingerprint of every number in it. A changed value anywhere fails this;
/// after rebuilding the table on purpose (`hellofork-dev usda-table`, `data/USDA.md`), put the new fingerprint
/// here.
#[test]
fn table_fingerprint() {
    let mut sum = 0.0;
    let mut cells = 0;
    for (row, line) in TABLE_TSV.lines().skip(1).enumerate() {
        for (col, cell) in line.split('\t').enumerate().skip(3).take(15) {
            if let Ok(v) = cell.parse::<f64>() {
                sum += v * ((row % 97 + 1) * (col + 1)) as f64;
                cells += 1;
            }
        }
    }
    let rows = TABLE_TSV.lines().count() - 1;
    let got: Value =
        json!({ "rows": rows, "cells": cells, "sum": (sum * 1000.0).round() / 1000.0 });
    assert_eq!(
        got,
        json!({ "rows": 210, "cells": 2402, "sum": 107423358.08 }),
        "update after a deliberate rebuild"
    );
}
