//! The whole flow in Demo mode (ticket #94): on a clean data folder with no Agent CLI anywhere, one test picks
//! "Try it without an Agent" and walks onboarding → Plan → Menu (with a swap) → Recipe → Box → Fill List → Order
//! (Store list) → Cook through `Core::call`, as the screens do. The Demo Agent answers from the bundled demo
//! recipe set, so no Agent process runs (the finder looks only in an empty folder, and the runner refuses Demo),
//! and every outside HTTP request goes to a local proxy that refuses it and records it: none may try, since every
//! picture is drawn locally. No Instacart.
//!
//! A binary of its own, like `whole_flow.rs`: it sets proxy variables for the whole process.
#![cfg(unix)]

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hellofork_core::agent::demo;
use hellofork_core::order::{fill_list, fill_sources};
use hellofork_core::types::*;
use hellofork_core::{Core, CoreConfig, ErrorCode, api, weeks};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// A local HTTP proxy that answers every request `403` and records its request line.
fn refusing_proxy() -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for sock in listener.incoming() {
            let Ok(mut sock) = sock else { return };
            let mut buf = [0u8; 4096];
            let n = sock.read(&mut buf).unwrap_or(0);
            let head = String::from_utf8_lossy(&buf[..n]);
            log.lock()
                .unwrap()
                .push(head.lines().next().unwrap_or_default().to_string());
            let _ = sock.write_all(
                b"HTTP/1.1 403 Forbidden\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
            );
        }
    });
    (url, seen)
}

async fn call(core: &Core, method: &str, args: Value) -> Value {
    assert!(
        api::METHOD_NAMES.contains(&method),
        "{method} is not a core method"
    );
    core.call(method, args)
        .await
        .unwrap_or_else(|e| panic!("{method}: {e}"))
}

async fn call_as<T: DeserializeOwned>(core: &Core, method: &str, args: Value) -> T {
    serde_json::from_value(call(core, method, args).await).unwrap()
}

async fn until<T, F, Fut>(step: &str, mut check: F) -> T
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Option<T>>,
{
    let start = Instant::now();
    loop {
        if let Some(v) = check().await {
            return v;
        }
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "{step}: timed out"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn finished_job(core: &Core, step: &str, id: &str) -> Job {
    until(step, || async {
        let job: Job = call_as(core, "jobs.get", json!({ "id": id })).await;
        matches!(
            job.status,
            JobStatus::Done | JobStatus::NoRecipe | JobStatus::Failed | JobStatus::Cancelled
        )
        .then_some(job)
    })
    .await
}

#[tokio::test]
async fn the_demo_flow_on_a_clean_data_folder_with_no_agent() {
    let (proxy, outside) = refusing_proxy();
    // SAFETY: the only test in this binary, before the core starts any thread that could read the environment.
    unsafe {
        for name in [
            "HTTPS_PROXY",
            "https_proxy",
            "HTTP_PROXY",
            "http_proxy",
            "ALL_PROXY",
            "all_proxy",
        ] {
            std::env::set_var(name, &proxy);
        }
        std::env::set_var("NO_PROXY", "localhost,127.0.0.1");
        std::env::set_var("no_proxy", "localhost,127.0.0.1");
    }
    let data = tempfile::tempdir().unwrap();
    // No Agent CLI: the finder looks only here, and it stays empty.
    let agents = tempfile::tempdir().unwrap();
    let core = Core::new(CoreConfig {
        data_dir: data.path().to_path_buf(),
        yt_dlp: None,
        ffmpeg: Some(PathBuf::from("/nonexistent/ffmpeg")),
        web_dist: None,
        agent_dirs: Some(vec![agents.path().to_path_buf()]),
    });
    let week = weeks::week_id(weeks::today());

    // ------------------------------------------------ Onboarding
    let step = "Onboarding";
    let fresh: Settings = call_as(&core, "settings.get", Value::Null).await;
    assert_eq!(fresh.agent, None, "{step}");
    for kind in ["claude", "codex", "gemini"] {
        let status: AgentStatus = call_as(&core, "agent.detect", json!({ "kind": kind })).await;
        assert!(!status.installed, "{step}: no {kind} on this machine");
    }
    // Choose your AI → Try it without an Agent: ready at once.
    let status: AgentStatus = call_as(&core, "agent.detect", json!({"kind": "demo"})).await;
    assert!(status.installed, "{step}");
    assert_eq!(status.signed_in, Some(true), "{step}");
    call(
        &core,
        "settings.update",
        json!({"patch": {"agent": "demo", "reach": null}}),
    )
    .await;
    // Connect Instacart: Demo is list only.
    let reach: ReachCheck = call_as(&core, "agent.checkInstacart", json!({"kind": "demo"})).await;
    assert_eq!(reach.reach, InstacartReach::ListOnly, "{step}");
    call(&core, "settings.update", json!({"patch": {"reach": reach}})).await;
    // Pick your store: typed, no Instacart listing.
    let typed =
        json!({"id": "corner-grocer", "name": "Corner Grocer", "logoUrl": null, "source": "typed"});
    let onboarded: Settings = call_as(
        &core,
        "settings.update",
        json!({"patch": {"store": typed, "postalCode": "02139", "onboarded": true}}),
    )
    .await;
    assert_eq!(onboarded.agent, Some(AgentKind::Demo), "{step}");
    assert!(onboarded.onboarded, "{step}");

    // ------------------------------------------------ Plan
    let step = "Plan";
    let plan = json!({
        "preferences": ["meat_and_veggies", "quick_and_easy"],
        "people": 4,
        "recipesPerWeek": 2,
        "avoidAllergens": ["peanuts"],
        "avoidIngredients": ["cilantro"],
        "notes": "",
        "diet": "everything",
        "tastes": {"likes": [], "dislikes": [{"kind": "protein", "option": "pork"}]},
        "goals": ["save_time"],
        "nutritionGoals": ["high_protein"]
    });
    assert_eq!(
        call(&core, "menu.savePlan", json!({ "plan": plan })).await,
        plan,
        "{step}"
    );
    let typed_plan: Plan = serde_json::from_value(plan.clone()).unwrap();

    // ------------------------------------------------ Menu
    let step = "Menu";
    let job: Job = call_as(&core, "menu.writeMenu", json!({ "week": week })).await;
    let job = finished_job(&core, step, &job.id).await;
    assert_eq!(job.status, JobStatus::Done, "{step}: {job:?}");
    let menu: Menu = call_as(&core, "menu.getMenu", json!({ "week": week })).await;
    assert_eq!(menu.status, MenuStatus::Ready, "{step}");
    assert_eq!(menu.cards.len(), 6, "{step}: 3 cards per recipe a week");
    assert_eq!(menu.note, None, "{step}: a full Menu");
    let ranked: Vec<String> = demo::ranked(&typed_plan)
        .iter()
        .map(|r| r.title.clone())
        .collect();
    let titles: Vec<String> = menu.cards.iter().map(|c| c.title.clone()).collect();
    assert_eq!(titles, ranked[..6], "{step}: the Demo's picks");
    // Every card has its drawn picture, with no network behind it.
    for c in &menu.cards {
        assert!(
            !c.picture.icons.is_empty(),
            "{step}: {} has a picture",
            c.title
        );
    }
    for c in &menu.cards {
        assert_eq!(
            c.origin,
            Origin::Agent {
                agent: AgentKind::Demo
            },
            "{step}"
        );
        assert_ne!(c.main_protein, "pork", "{step}: pork is disliked");
    }
    // Swap the last card: the next unused demo recipe takes its place.
    let out = menu.cards[5].clone();
    let job: Job = call_as(
        &core,
        "menu.swapCard",
        json!({"week": week, "recipeId": out.id}),
    )
    .await;
    let job = finished_job(&core, step, &job.id).await;
    assert_eq!(job.status, JobStatus::Done, "{step}: swap {job:?}");
    let menu: Menu = call_as(&core, "menu.getMenu", json!({ "week": week })).await;
    assert_eq!(menu.cards.len(), 6, "{step}");
    assert_eq!(menu.cards[5].title, ranked[6], "{step}: the next unused");
    let picks = [menu.cards[0].id.clone(), menu.cards[1].id.clone()];
    call(
        &core,
        "menu.setPicks",
        json!({"week": week, "picks": picks}),
    )
    .await;

    // ------------------------------------------------ Recipe
    let step = "Recipe";
    let menu: Menu = until(step, || async {
        let menu: Menu = call_as(&core, "menu.getMenu", json!({ "week": week })).await;
        menu.cards
            .iter()
            .all(|c| matches!(c.recipe_status, RecipeStatus::Ready | RecipeStatus::Failed))
            .then_some(menu)
    })
    .await;
    for card in &menu.cards {
        assert_eq!(
            card.recipe_status,
            RecipeStatus::Ready,
            "{step}: {}",
            card.title
        );
    }
    for id in &picks {
        let recipe: Recipe = call_as(&core, "recipe.get", json!({ "id": id })).await;
        let source = demo::recipes()
            .iter()
            .find(|r| r.title == recipe.draft.title)
            .unwrap();
        // The demo recipe with the core's own nutrition (ticket #105), the same computation as an Agent's.
        let mut source = source.clone();
        hellofork_core::nutrition::derive(&mut source);
        // ticket #148: and each step's picture, which the core adds on every read.
        let ingredients = source.ingredients.clone();
        for s in &mut source.steps {
            s.picture = hellofork_core::pictures::step_picture(s, &ingredients);
        }
        // end ticket #148
        assert_eq!(recipe.draft, source, "{step}: the demo recipe, as checked");
        assert!(
            !recipe.draft.allergens.contains(&Allergen::Peanuts),
            "{step}"
        );
        let scaled: ScaledRecipe =
            call_as(&core, "recipe.scale", json!({"id": id, "people": 4})).await;
        assert_eq!((scaled.people, scaled.factor), (4, 2.0), "{step}");
    }

    // ------------------------------------------------ Box and Fill List
    let step = "Box";
    let week_box: WeekBox = call_as(&core, "order.getBox", json!({ "week": week })).await;
    assert_eq!(week_box.people, 4, "{step}");
    assert_eq!(
        week_box.recipe_ids.iter().collect::<BTreeSet<_>>(),
        picks.iter().collect(),
        "{step}: the picks"
    );
    let order_lines: BTreeSet<&str> = week_box
        .lines
        .iter()
        .filter(|l| !l.pantry)
        .map(|l| l.id.as_str())
        .collect();
    assert!(!order_lines.is_empty(), "{step}");
    assert!(
        week_box.lines.iter().any(|l| l.pantry && l.name == "Salt"),
        "{step}: salt stays in the Pantry"
    );
    // Fill List = Box − Pantry: every Order line once, no Pantry line.
    let fill = fill_list(&fill_sources(&week_box));
    let mut on_fill: Vec<&str> = fill
        .iter()
        .flat_map(|e| e.line_ids.iter().map(String::as_str))
        .collect();
    on_fill.sort_unstable();
    assert_eq!(
        on_fill,
        order_lines.iter().copied().collect::<Vec<_>>(),
        "Fill List"
    );

    // ------------------------------------------------ Order (Store list)
    let step = "Order";
    let list: StoreList = call_as(&core, "order.storeList", json!({ "week": week })).await;
    let items: BTreeSet<&str> = list.items.iter().map(|i| i.line_id.as_str()).collect();
    assert_eq!(
        items, order_lines,
        "{step}: the Store list is the Order lines"
    );
    for item in &list.items {
        assert!(
            item.search_url
                .starts_with("https://www.instacart.com/store/s?k="),
            "{step}: {}",
            item.search_url
        );
    }
    let err = core
        .call("order.start", json!({ "week": week }))
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid, "{step}: no cart in Demo");
    assert_eq!(
        call(&core, "order.getResult", json!({ "week": week })).await,
        Value::Null,
        "{step}"
    );

    // ------------------------------------------------ Cook
    let step = "Cook";
    let recipe: Recipe = call_as(&core, "recipe.get", json!({ "id": picks[0] })).await;
    assert!(recipe.draft.steps.len() >= 3, "{step}");
    assert!(
        recipe.draft.steps.iter().any(|s| s.timer_minutes.is_some()),
        "{step}: a timer"
    );
    let card: RecipeCard = call_as(
        &core,
        "recipe.markCooked",
        json!({"id": picks[0], "week": week, "cooked": true}),
    )
    .await;
    assert!(card.cooked, "{step}");

    // ------------------------------------------------ Nothing ran, nothing left
    let db = core.store().await.unwrap();
    let jobs = db.recent_jobs(100).await.unwrap();
    assert!(
        jobs.iter().all(|j| j.kind != JobKind::Order),
        "no Order job"
    );
    assert!(
        jobs.iter().all(|j| j.status != JobStatus::Failed),
        "every job done: {jobs:?}"
    );
    assert_eq!(
        std::fs::read_dir(agents.path()).unwrap().count(),
        0,
        "no Agent CLI appeared"
    );
    // Demo pictures need no network: the refusing proxy saw no request at all.
    let outside = outside.lock().unwrap().clone();
    assert!(
        outside.is_empty(),
        "Demo never tries the internet: {outside:?}"
    );
}
