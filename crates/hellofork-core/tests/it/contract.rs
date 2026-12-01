//! The contract, checked from the Rust side:
//! - the shared fixtures (src/data/fixtures) parse into the core types and serialize back unchanged;
//! - the method table matches src/data/fixtures/methods.json (the TS side checks the same file);
//! - every method is a stub that answers `not_built_yet`;
//! - src/data/schemas/contract.schema.json is current (`UPDATE_SCHEMAS=1 cargo test` rewrites it).

use std::path::PathBuf;

use hellofork_core::types::*;
use hellofork_core::{Core, CoreConfig, CoreError, ErrorCode, api, schema};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(name: &str) -> Value {
    let path = repo().join("src/data/fixtures").join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Numbers compared as f64, so `12` in a fixture equals the `12.0` an f64 field writes back.
fn normalize(v: Value) -> Value {
    match v {
        Value::Number(n) => json!(n.as_f64().expect("finite")),
        Value::Array(a) => Value::Array(a.into_iter().map(normalize).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, normalize(v))).collect()),
        other => other,
    }
}

fn round_trip<T: Serialize + DeserializeOwned>(name: &str) -> T {
    let raw = fixture(name);
    let parsed: T = serde_json::from_value(raw.clone()).unwrap_or_else(|e| panic!("{name}: {e}"));
    let back = serde_json::to_value(&parsed).expect("serializes");
    assert_eq!(
        normalize(back),
        normalize(raw),
        "{name} does not round-trip unchanged"
    );
    parsed
}

#[test]
fn fixtures_round_trip() {
    let recipes: Vec<Recipe> = round_trip("recipes.json");
    assert!(recipes.len() >= 3);
    let menu: Menu = round_trip("menu.json");
    for pick in &menu.picks {
        assert!(
            menu.cards.iter().any(|c| &c.id == pick),
            "pick {pick} has no card"
        );
    }
    round_trip::<Plan>("plan.json");
    let week_box: WeekBox = round_trip("box.json");
    assert!(
        week_box.lines.iter().any(|l| l.pantry),
        "the Box fixture shows a Pantry item"
    );
    round_trip::<OrderResult>("order-result.json");
    round_trip::<Settings>("settings.json");
    round_trip::<Vec<WeekSummary>>("weeks.json");
    round_trip::<Vec<Job>>("jobs.json");
}

#[test]
fn recipe_steps_point_at_their_ingredients() {
    let recipes: Vec<Recipe> = serde_json::from_value(fixture("recipes.json")).unwrap();
    for r in &recipes {
        for s in &r.draft.steps {
            for id in &s.ingredient_ids {
                assert!(
                    r.draft.ingredients.iter().any(|i| &i.id == id),
                    "{}: step {} names {id}",
                    r.id,
                    s.index
                );
            }
        }
    }
}

#[test]
fn method_table_matches_methods_json() {
    let shared = fixture("methods.json");
    let names: Vec<String> = serde_json::from_value(shared["methods"].clone()).unwrap();
    let desktop: Vec<String> = serde_json::from_value(shared["desktopOnly"].clone()).unwrap();
    assert_eq!(names, api::METHOD_NAMES);
    assert_eq!(desktop, api::DESKTOP_ONLY);
    assert!(api::allowed_on_phone("menu.getMenu"));
    assert!(!api::allowed_on_phone("order.start"));
    assert!(!api::allowed_on_phone("nope.nothing"));
}

/// Arguments that parse for every method, so each call reaches its stub.
fn sample_args(method: &str) -> Value {
    let recipe = "r_honey_garlic_chicken";
    match method {
        "agent.detect" | "agent.install" | "agent.signIn" | "agent.checkInstacart" => {
            json!({"kind": "claude"})
        }
        "agent.listStores" => json!({"kind": "claude", "postalCode": "94110"}),
        "settings.update" => json!({"patch": {"postalCode": "94110", "cookieBrowser": null}}),
        "settings.openExternal" => json!({"url": "https://example.com"}),
        "menu.savePlan" => json!({"plan": fixture("plan.json")}),
        "menu.getMenu" | "menu.writeMenu" | "order.getBox" | "order.start" | "order.getResult"
        | "order.storeList" => {
            json!({"week": "2026-W49"})
        }
        "menu.setPicks" => json!({"week": "2026-W49", "picks": [recipe]}),
        "menu.swapCard" => json!({"week": "2026-W49", "recipeId": recipe}),
        "menu.addToWeek" => json!({"recipeId": recipe, "week": "2026-W50"}),
        "menu.markOrdered" => json!({"week": "2026-W49", "ordered": true}),
        "recipe.get" | "recipe.write" => json!({"id": recipe}),
        "recipe.scale" => json!({"id": recipe, "people": 4}),
        "recipe.markCooked" => json!({"id": recipe, "week": "2026-W49", "cooked": true}),
        "recipe.keepAwake" => json!({"on": true}),
        "order.setPantry" => json!({"week": "2026-W49", "lineId": "honey|tbsp", "pantry": false}),
        "order.setChecked" => json!({"week": "2026-W49", "lineId": "honey|tbsp", "checked": true}),
        "order.answer" => json!({"jobId": "j_order_w49", "answer": "keep_items"}),
        "videoImport.start" => {
            json!({"url": "https://www.youtube.com/shorts/sample00001", "week": "2026-W49"})
        }
        "videoImport.addToBox" => {
            json!({"recipeId": recipe, "week": "2026-W50", "swapOut": null})
        }
        "cookbook.get" | "cookbook.save" | "cookbook.unsave" => json!({"recipeId": recipe}),
        "cookbook.putOnWeek" => json!({"recipeId": recipe, "week": "2026-W50", "swapOut": null}),
        "recipe.rate" => json!({"id": recipe, "stars": 5}),
        "recipe.shareText" => json!({"id": recipe, "people": 4}),
        "recipe.similar" => json!({"id": recipe}),
        "jobs.get" => json!({"id": "j_menu_w50"}),
        _ => Value::Null,
    }
}

/// Methods a ticket has filled in (they have their own tests). One line per method, so tickets merge cleanly.
const BUILT: &[&str] = &[
    // Ticket #3 (storage): tests/it/storage.rs.
    "settings.get",
    "settings.update",
    "menu.getPlan",
    "menu.savePlan",
    "menu.listWeeks",
    "menu.getMenu",
    "menu.setPicks",
    "menu.listPastWeeks",
    "recipe.get",
    "jobs.get",
    // Ticket #5 (Agent runner, onboarding): tests/it/agent_runner.rs. They run an Agent CLI or open the browser.
    "agent.detectAll",
    "agent.detect",
    "agent.install",
    "agent.signIn",
    "agent.checkInstacart",
    "agent.listStores",
    "settings.openExternal",
    // Ticket #7 (Box): tests/it/week_box.rs.
    "order.getBox",
    "order.setPantry",
    "order.setChecked",
    // Ticket #10 (Order): tests/it/order.rs. order.start and order.answer run an Agent CLI.
    "order.start",
    "order.answer",
    "order.getResult",
    "order.storeList",
    // Ticket #9 (Recipe page, cook mode): tests/it/recipes.rs. recipe.write runs the Agent; keepAwake holds a
    // real power assertion.
    "recipe.write",
    "recipe.scale",
    "recipe.markCooked",
    "recipe.keepAwake",
    // Ticket #8 (Menu writing, swap): tests/it/menu.rs. They run the person's Agent.
    "menu.writeMenu",
    "menu.swapCard",
    // Ticket #12 (Video import): tests/it/video_import.rs. They run yt-dlp, ffmpeg and the Agent.
    "videoImport.start",
    "videoImport.list",
    // Ticket #111 (Video import, "Add to my Box"): tests/it/add_to_box.rs.
    "videoImport.addToBox",
    // Ticket #11 (Past weeks re-add): tests/it/past_weeks.rs.
    "menu.addToWeek",
    // Ticket #112 (Ordered weeks): tests/it/ordered.rs.
    "menu.markOrdered",
    // Ticket #108 (Cookbook and Ratings): tests/it/cookbook.rs.
    "cookbook.list",
    "cookbook.get",
    "cookbook.save",
    "cookbook.unsave",
    "cookbook.putOnWeek",
    "recipe.rate",
    // Ticket #109 (Share and print): tests/it/recipe_text.rs.
    "recipe.shareText",
    // Ticket #110 (Similar recipes): tests/it/similar.rs.
    "recipe.similar",
    // Ticket #107 (Price estimates): tests/it/prices.rs.
    "menu.priceEstimate",
    // Ticket #13 (Phone companion): tests/it/companion.rs. phone.start opens a server on the network.
    "phone.start",
    "phone.stop",
    "phone.status",
];

#[tokio::test]
async fn every_unbuilt_method_is_a_not_built_yet_stub() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::new(CoreConfig::new(dir.path().to_path_buf()));
    for method in api::METHOD_NAMES.iter().filter(|m| !BUILT.contains(m)) {
        let err = core
            .call(method, sample_args(method))
            .await
            .expect_err(method);
        assert_eq!(err.code, ErrorCode::NotBuiltYet, "{method}: {err}");
        assert_eq!(err.message, format!("{method} is not built yet"));
    }
}

#[tokio::test]
async fn bad_calls_name_the_problem() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::new(CoreConfig::new(dir.path().to_path_buf()));
    let err = core.call("menu.nope", Value::Null).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::UnknownMethod);
    let err = core.call("menu.getMenu", json!({})).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidArgs);
    let err = core
        .call("menu.getMenu", json!({"week": "2026-W49", "extra": 1}))
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidArgs);
    let err = core
        .call("recipe.scale", json!({"id": "r", "people": "four"}))
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidArgs);
}

#[test]
fn errors_serialize_as_code_and_message() {
    let e = CoreError::not_built_yet("menu.getMenu");
    assert_eq!(
        serde_json::to_value(&e).unwrap(),
        json!({"code": "not_built_yet", "message": "menu.getMenu is not built yet"})
    );
}

#[test]
fn settings_patch_tells_absent_from_null() {
    let p: SettingsPatch =
        serde_json::from_value(json!({"cookieBrowser": null, "postalCode": "94110"})).unwrap();
    assert_eq!(p.cookie_browser, Some(None));
    assert_eq!(p.postal_code, Some(Some("94110".to_string())));
    assert_eq!(p.agent, None);
    assert_eq!(
        serde_json::to_value(&p).unwrap(),
        json!({"cookieBrowser": null, "postalCode": "94110"})
    );
}

#[test]
fn agent_output_schemas_exist() {
    for name in schema::AGENT_OUTPUTS {
        let s = schema::agent_output(name).unwrap();
        assert_eq!(s["title"], *name);
        assert_eq!(s["type"], "object");
    }
    assert!(schema::agent_output("Nope").is_none());
    let recipe = schema::agent_output("RecipeDraft").unwrap();
    let required: Vec<&str> = recipe["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    for field in [
        "title",
        "ingredients",
        "steps",
        "nutrition",
        "allergens",
        "utensils",
        "baseServings",
    ] {
        assert!(required.contains(&field), "RecipeDraft requires {field}");
    }
}

/// Every object in `v` requires all its properties, allows no others, and nothing carries a `format`.
fn assert_strict(v: &Value, at: &str) {
    match v {
        Value::Object(o) => {
            assert!(!o.contains_key("format"), "{at}: format left in");
            if let Some(Value::Object(props)) = o.get("properties") {
                assert_eq!(o["additionalProperties"], json!(false), "{at}");
                let req: Vec<&str> = o["required"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|r| r.as_str().unwrap())
                    .collect();
                for k in props.keys() {
                    assert!(req.contains(&k.as_str()), "{at}: {k} not required");
                }
            }
            for (k, c) in o {
                if k == "properties" || k == "$defs" {
                    for (name, s) in c.as_object().unwrap() {
                        assert_strict(s, &format!("{at}/{k}/{name}"));
                    }
                } else {
                    assert_strict(c, &format!("{at}/{k}"));
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|c| assert_strict(c, at)),
        _ => {}
    }
}

#[test]
fn agent_output_schemas_are_strict() {
    for name in schema::AGENT_OUTPUTS {
        assert_strict(&schema::agent_output(name).unwrap(), name);
    }
}

#[test]
fn dev_cli_calls_a_method_and_prints_json() {
    let dir = tempfile::tempdir().unwrap();
    let dev = |args: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_hellofork-dev"))
            .args(["--data-dir", dir.path().to_str().unwrap(), "call"])
            .args(args)
            .output()
            .expect("runs")
    };
    let out = dev(&["menu.getMenu", r#"{"week":"2026-W49"}"#]);
    assert_eq!(out.status.code(), Some(0));
    let printed: Value = serde_json::from_slice(&out.stdout).expect("prints JSON");
    assert_eq!(printed["status"], "empty");
    let out = dev(&["menu.getMenu", r#"{"week":"2026-W99"}"#]);
    assert_eq!(out.status.code(), Some(1));
    let printed: Value = serde_json::from_slice(&out.stdout).expect("prints JSON");
    assert_eq!(printed["code"], "invalid_args");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_hellofork-dev"))
        .args(["schema", "RecipeDraft"])
        .output()
        .expect("runs");
    assert!(out.status.success());
    let s: Value = serde_json::from_slice(&out.stdout).expect("prints JSON");
    assert_eq!(s["title"], "RecipeDraft");
}

#[test]
fn contract_schema_file_is_current() {
    let path = repo().join("src/data/schemas/contract.schema.json");
    let fresh = serde_json::to_string_pretty(&schema::contract()).unwrap() + "\n";
    if std::env::var_os("UPDATE_SCHEMAS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &fresh).unwrap();
        return;
    }
    let committed = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed == fresh,
        "{} is stale: run `UPDATE_SCHEMAS=1 cargo test -p hellofork-core`",
        path.display()
    );
}
