//! Similar recipes (ticket #110), through the core API (`recipe.similar`): ranking on a fixed set, never the Recipe
//! itself nor another copy of it, never more than 8, Pantry items left out of the shared ingredients, dishes rated
//! 1-2 left out, an empty row when nothing is similar, and no Agent run (Demo too).

use std::path::PathBuf;

use hellofork_core::agent::demo;
use hellofork_core::types::*;
use hellofork_core::{Core, CoreConfig, ErrorCode};
use serde::de::DeserializeOwned;
use serde_json::json;

fn fixture<T: DeserializeOwned>(name: &str) -> T {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../src/data/fixtures")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
}

const CHICKEN: &str = "r_honey_garlic_chicken";
const SALMON: &str = "r_lemon_butter_salmon";

/// A demo recipe as a stored Recipe, with a fixed id ("r_demo_thai_basil_chicken_stir_fry").
fn demo_recipe(title: &str) -> Recipe {
    let draft = demo::recipes()
        .iter()
        .find(|d| d.title == title)
        .unwrap_or_else(|| panic!("no demo recipe {title}"))
        .clone();
    Recipe {
        id: demo_id(title),
        draft,
        picture: DishPicture::default(),
        ingredient_icons: Default::default(),
        warnings: vec![],
        origin: Origin::Agent {
            agent: AgentKind::Demo,
        },
        created_at: "2026-11-20T00:00:00Z".into(),
    }
}

fn demo_id(title: &str) -> String {
    format!(
        "r_demo_{}",
        title
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join("_")
    )
}

/// A core on its own data folder holding the fixture Recipes plus these demo ones.
async fn core_with(demo_titles: &[&str]) -> (tempfile::TempDir, Core) {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::new(CoreConfig::new(dir.path().to_path_buf()));
    let store = core.store().await.unwrap();
    for recipe in fixture::<Vec<Recipe>>("recipes.json") {
        store.save_recipe(&recipe).await.unwrap();
    }
    for title in demo_titles {
        store.save_recipe(&demo_recipe(title)).await.unwrap();
    }
    store
        .save_plan(&fixture::<Plan>("plan.json"))
        .await
        .unwrap();
    (dir, core)
}

async fn similar(core: &Core, id: &str) -> Vec<RecipeCard> {
    let out = core
        .call("recipe.similar", json!({ "id": id }))
        .await
        .unwrap_or_else(|e| panic!("recipe.similar {id}: {e}"));
    serde_json::from_value(out).unwrap()
}

fn titles(cards: &[RecipeCard]) -> Vec<&str> {
    cards.iter().map(|c| c.title.as_str()).collect()
}

const STIR_FRY: &str = "Thai Basil Chicken Stir Fry";
const MISO_SALMON: &str = "Honey Miso Salmon";

#[tokio::test]
async fn the_chicken_stir_fry_ranks_above_the_salmon_for_a_chicken_recipe() {
    let (_dir, core) = core_with(&[MISO_SALMON, STIR_FRY]).await;
    let cards = similar(&core, CHICKEN).await;
    // The stir fry shares the protein and three main ingredients (jasmine rice, garlic, soy sauce); the miso
    // salmon only honey and jasmine rice. The tacos share nothing, and the lemon butter salmon only garlic.
    assert_eq!(titles(&cards), [STIR_FRY, MISO_SALMON]);
    for card in &cards {
        assert_eq!(card.recipe_status, RecipeStatus::Ready, "{}", card.title);
        assert!(!card.cooked);
        assert!(
            !card.picture.icons.is_empty(),
            "{} has its dish picture",
            card.title
        );
    }
}

#[tokio::test]
async fn never_the_recipe_itself_nor_another_copy_of_it_and_never_more_than_8() {
    let all: Vec<&str> = demo::recipes().iter().map(|d| d.title.as_str()).collect();
    let (_dir, core) = core_with(&all).await;
    // A second copy of the stir fry under another id (the same dish written again).
    let mut copy = demo_recipe(STIR_FRY);
    copy.id = "r_thai_basil_again".into();
    copy.created_at = "2026-11-25T00:00:00Z".into();
    core.store()
        .await
        .unwrap()
        .save_recipe(&copy)
        .await
        .unwrap();

    let source = demo_id(STIR_FRY);
    let cards = similar(&core, &source).await;
    assert!(!cards.is_empty());
    assert!(
        cards.len() <= 8,
        "{} cards: {:?}",
        cards.len(),
        titles(&cards)
    );
    assert!(
        cards.iter().all(|c| c.title != STIR_FRY),
        "itself or its copy: {:?}",
        titles(&cards)
    );
    // Its closest dishes are the other chicken ones and the other stir fry.
    assert!(
        titles(&cards).contains(&"Ginger Tofu Stir Fry"),
        "{:?}",
        titles(&cards)
    );
    assert!(
        titles(&cards).contains(&"Honey Garlic Chicken"),
        "{:?}",
        titles(&cards)
    );
    // And no dish shows twice.
    let mut seen: Vec<&str> = titles(&cards);
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), cards.len());

    // With 30 Recipes stored, every one of them still gets at most 8.
    for id in [CHICKEN, SALMON, "r_sweet_potato_tacos"] {
        let cards = similar(&core, id).await;
        assert!(cards.len() <= 8, "{id}: {}", cards.len());
        assert!(cards.iter().all(|c| c.id != id));
    }
}

#[tokio::test]
async fn pantry_items_are_not_shared_ingredients() {
    let (_dir, core) = core_with(&[MISO_SALMON, STIR_FRY]).await;
    // Honey and jasmine rice become the person's own Pantry staples: the miso salmon has nothing left in common
    // with the chicken.
    core.call(
        "settings.update",
        json!({"patch": {"staples": ["salt", "black pepper", "olive oil", "honey", "jasmine rice"]}}),
    )
    .await
    .unwrap();
    let cards = similar(&core, CHICKEN).await;
    assert_eq!(titles(&cards), [STIR_FRY]);
}

#[tokio::test]
async fn a_dish_rated_1_or_2_never_shows() {
    let (_dir, core) = core_with(&[MISO_SALMON, STIR_FRY]).await;
    let stir_fry = demo_id(STIR_FRY);
    core.call("recipe.rate", json!({"id": stir_fry, "stars": 2}))
        .await
        .unwrap();
    assert_eq!(titles(&similar(&core, CHICKEN).await), [MISO_SALMON]);
    core.call("recipe.rate", json!({"id": stir_fry, "stars": 3}))
        .await
        .unwrap();
    assert_eq!(
        titles(&similar(&core, CHICKEN).await),
        [STIR_FRY, MISO_SALMON]
    );
}

#[tokio::test]
async fn nothing_similar_gives_an_empty_row_and_an_unwritten_recipe_is_not_found() {
    let (_dir, core) = core_with(&[]).await;
    // The lemon butter salmon shares only garlic with the chicken and nothing with the tacos.
    assert!(similar(&core, SALMON).await.is_empty());
    let err = core
        .call("recipe.similar", json!({"id": "r_nope"}))
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
}

#[tokio::test]
async fn works_in_demo_and_runs_no_agent() {
    let (_dir, core) = core_with(&[MISO_SALMON, STIR_FRY]).await;
    core.call("settings.update", json!({"patch": {"agent": "demo"}}))
        .await
        .unwrap();
    let cards = similar(&core, CHICKEN).await;
    assert_eq!(titles(&cards), [STIR_FRY, MISO_SALMON]);
    let store = core.store().await.unwrap();
    assert!(
        store.recent_jobs(50).await.unwrap().is_empty(),
        "no job started"
    );
    // Nothing was written to fill the row: the same Recipes are stored.
    assert_eq!(store.recipes().await.unwrap().len(), 5);
}
