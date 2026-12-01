//! The Recipe text (ticket #109) through the core API: `recipe.shareText` for a known fixture Recipe at 2 and 4
//! servings reads exactly as `src/data/fixtures/recipe-text-cases.json` says (the front end's fake answers the same
//! cases, so the screen tests copy and share these words). `UPDATE_FIXTURES=1` rewrites the file from the core.
//! Also: every amount line follows the servings, and a servings value outside 2/3/4/6 is refused.
#![cfg(unix)]

use std::path::PathBuf;

use hellofork_core::types::*;
use hellofork_core::{Core, CoreConfig, ErrorCode};
use serde::{Deserialize, Serialize};
use serde_json::json;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/data/fixtures")
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Case {
    recipe_id: String,
    people: u8,
    text: String,
}

/// A core on its own data folder, with the fixture Recipes stored. No week is touched.
async fn core() -> (tempfile::TempDir, Core) {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::new(CoreConfig::new(dir.path().to_path_buf()));
    let store = core.store().await.unwrap();
    let recipes: Vec<Recipe> =
        serde_json::from_str(&std::fs::read_to_string(fixtures().join("recipes.json")).unwrap())
            .unwrap();
    for recipe in recipes {
        store.save_recipe(&recipe).await.unwrap();
    }
    (dir, core)
}

async fn share_text(core: &Core, id: &str, people: u8) -> String {
    let v = core
        .call("recipe.shareText", json!({ "id": id, "people": people }))
        .await
        .unwrap();
    v.as_str().expect("a string").to_string()
}

#[tokio::test]
async fn the_recipe_text_for_a_known_recipe_at_2_and_4_servings() {
    let (_dir, core) = core().await;
    let path = fixtures().join("recipe-text-cases.json");
    if std::env::var_os("UPDATE_FIXTURES").is_some() {
        let mut cases = Vec::new();
        for people in [2, 4] {
            let text = share_text(&core, "r_honey_garlic_chicken", people).await;
            cases.push(Case {
                recipe_id: "r_honey_garlic_chicken".into(),
                people,
                text,
            });
        }
        std::fs::write(&path, serde_json::to_string_pretty(&cases).unwrap() + "\n").unwrap();
    }
    let cases: Vec<Case> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(
        cases.iter().map(|c| c.people).collect::<Vec<_>>(),
        [2, 4],
        "the shared cases cover 2 and 4 servings"
    );
    for case in &cases {
        let text = share_text(&core, &case.recipe_id, case.people).await;
        assert_eq!(text, case.text, "{} at {}", case.recipe_id, case.people);
    }

    let two = &cases[0].text;
    let four = &cases[1].text;
    assert!(
        two.starts_with("Honey Garlic Chicken\nwith Roasted Broccoli & Jasmine Rice\n\nServes 2\n")
    );
    assert!(four.contains("\nServes 4\n"));
    // Ingredients scaled to the servings, Pantry items apart, "to taste" without an amount.
    assert!(two.contains("\n- 12 oz Boneless skinless chicken breasts\n"));
    assert!(four.contains("\n- 1½ lb Boneless skinless chicken breasts\n"));
    assert!(two.contains("\n- 3 cloves Garlic, minced\n"));
    assert!(four.contains("\n- 6 cloves Garlic, minced\n"));
    assert!(two.contains(
        "\nPantry items\n- 2 tbsp Olive oil\n- Salt, to taste\n- Black pepper, to taste\n"
    ));
    // Numbered steps with their titles, the Agent's bold marks gone, amounts in the text scaled too.
    assert!(
        two.contains("\nSteps\n1. Prep the aromatics\nWash and dry the produce. Mince the garlic.")
    );
    assert!(two.contains("1¼ cups water"));
    assert!(four.contains("2½ cups water"));
    assert!(!two.contains("**"));
    assert!(two.contains("\n6. Glaze and serve\n"));
}

#[tokio::test]
async fn the_recipe_text_refuses_other_servings_and_unknown_recipes() {
    let (_dir, core) = core().await;
    let err = core
        .call(
            "recipe.shareText",
            json!({ "id": "r_honey_garlic_chicken", "people": 5 }),
        )
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
    let err = core
        .call("recipe.shareText", json!({ "id": "r_nope", "people": 2 }))
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
}
